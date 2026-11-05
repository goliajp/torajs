//! The commonest frame-cell join, one Latin-1 code unit after a Latin-1
//! side shorter than the payload bound (a field and its separator),
//! shared by every `_into` kernel that borrows its side from a parent:
//! both widths are known, so the side's offset needs no scaling, the
//! header no width select, and the literal lands with one byte store.

use crate::concat_num::stack_cell;
use crate::copy::copy_short;
use crate::layout::{STR_DATA_OFF, STR_FLAG_IS_ASCII, STR_FLAG_IS_LATIN1, STR_POOL_PAYLOAD};
use crate::lit_meta::{LIT_META_LEN_MASK, LIT_META_LEN_SHIFT, lit_flags};

/// The low byte of `meta` for a literal of one Latin-1 code unit. That
/// byte holds the length field and the width flag and nothing else, so
/// one compare of it picks the shape out.
const ONE_LATIN1: u8 = (1 << LIT_META_LEN_SHIFT | STR_FLAG_IS_LATIN1 as u32) as u8;
const _: () = assert!(
    (LIT_META_LEN_MASK << LIT_META_LEN_SHIFT | STR_FLAG_IS_LATIN1 as u32) >> 8 == 0
        && STR_FLAG_IS_ASCII > 0xFF
);

/// `side + <literal>` in `buf` when the literal is one Latin-1 code
/// unit and the side, `len` units at `src` in a parent whose header
/// flags are `flags`, is Latin-1 and shorter than the payload bound;
/// `None` for anything else.
///
/// # Safety
///
/// When `flags` marks the parent Latin-1, `src` is readable for `len`
/// bytes; `buf` is 8-aligned with room for the header and
/// [`STR_POOL_PAYLOAD`] bytes.
#[inline(always)]
pub(crate) unsafe fn one_latin1_into(
    src: *const u8,
    len: u64,
    flags: u16,
    bits: u64,
    meta: u64,
    buf: *mut u8,
) -> Option<*mut u8> {
    if meta as u8 != ONE_LATIN1
        || flags & STR_FLAG_IS_LATIN1 == 0
        || len >= u64::from(STR_POOL_PAYLOAD)
    {
        return None;
    }
    let len = len as usize;
    let ascii = flags & lit_flags(meta) & STR_FLAG_IS_ASCII;
    unsafe {
        stack_cell(buf, len as u32 + 1, true, ascii);
        let dst = buf.add(STR_DATA_OFF);
        copy_short(dst, src, len);
        dst.add(len).write(bits as u8);
    }
    Some(buf)
}
