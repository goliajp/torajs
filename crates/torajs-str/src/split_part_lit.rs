//! `part + <literal>` where the part is the current element of a split
//! loop the compiler scans inline.
//!
//! Such a loop keeps each part as registers — its parent's payload
//! base, which is loop-invariant, and the part's offset and length in
//! code units — and writes no Substr for it unless the body needs one.
//! These kernels take the part in that form, so the concat reads no
//! view from memory: `pbase` is `parent + STR_DATA_OFF`, and the parent
//! header just below it gives the width and the ASCII mark. Otherwise
//! they are [`crate::concat_lit`]'s view kernels: the literal travels
//! as `(bits, meta)` immediates, the result takes the wider encoding,
//! and the frame form falls back to a fresh heap cell for a result past
//! the pooled payload or of mixed width.

use torajs_rc::HeapHeader;

use crate::concat_lit::{join_lit, one_latin1_into, side_lit_into};
use crate::join::Side;
use crate::layout::{STR_DATA_OFF, STR_FLAG_IS_LATIN1};

/// The header flags of the parent whose payload starts at `pbase`.
///
/// # Safety
///
/// `pbase` is `STR_DATA_OFF` past a valid Str heap block.
#[inline(always)]
unsafe fn parent_flags(pbase: *const u8) -> u16 {
    unsafe { (*(pbase.sub(STR_DATA_OFF) as *const HeapHeader)).flags }
}

/// The part as a join side.
///
/// # Safety
///
/// Same contract as [`__torajs_split_part_concat_lit`].
#[inline(always)]
unsafe fn part_side(pbase: *const u8, off: u64, len: u64) -> Side {
    unsafe {
        let flags = parent_flags(pbase);
        let shift = u32::from(flags & STR_FLAG_IS_LATIN1 == 0);
        Side {
            ptr: pbase.add((off as usize) << shift),
            len: len as u32,
            flags,
        }
    }
}

/// `part + <literal>` — fresh refcount-1 Str; the parent is borrowed.
///
/// # Safety
///
/// `pbase` is `STR_DATA_OFF` past a live Str heap block whose code
/// units `off .. off + len` exist; `bits` / `meta` describe a literal as
/// [`crate::concat_lit`] lays out.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_split_part_concat_lit(
    pbase: *const u8,
    off: u64,
    len: u64,
    bits: u64,
    meta: u64,
) -> *mut u8 {
    unsafe { join_lit(part_side(pbase, off, len), bits, meta, false, false) }
}

/// `part + <literal>` written into the caller's frame cell `buf` when
/// the result is a pooled-size payload of one width; answers `buf`,
/// whose static header makes every release of it a no-op. Any other
/// result is the fresh refcount-1 Str [`__torajs_split_part_concat_lit`]
/// answers, which the caller releases as before.
///
/// The commonest shape — one Latin-1 code unit after a Latin-1 part
/// shorter than the payload bound — is straight-line code here.
///
/// # Safety
///
/// Same contract as [`__torajs_split_part_concat_lit`]; `buf` is
/// 8-aligned with room for the header and [`STR_POOL_PAYLOAD`] bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_split_part_concat_lit_into(
    pbase: *const u8,
    off: u64,
    len: u64,
    bits: u64,
    meta: u64,
    buf: *mut u8,
) -> *mut u8 {
    unsafe {
        let src = pbase.add(off as usize);
        match one_latin1_into(src, len, parent_flags(pbase), bits, meta, buf) {
            Some(r) => r,
            None => part_lit_into_general(pbase, off, len, bits, meta, buf),
        }
    }
}

/// [`__torajs_split_part_concat_lit_into`] past its one-unit shortcut.
///
/// # Safety
///
/// Same contract as [`__torajs_split_part_concat_lit_into`].
#[cold]
#[inline(never)]
unsafe fn part_lit_into_general(
    pbase: *const u8,
    off: u64,
    len: u64,
    bits: u64,
    meta: u64,
    buf: *mut u8,
) -> *mut u8 {
    unsafe { side_lit_into(part_side(pbase, off, len), bits, meta, buf) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::__torajs_str_free;
    use crate::concat_lit::test_support::*;
    use crate::layout::STR_POOL_PAYLOAD;
    use alloc::vec;
    use alloc::vec::Vec;

    #[repr(align(8))]
    struct Frame([u8; STR_DATA_OFF + STR_POOL_PAYLOAD as usize]);

    fn base(p: *mut u8) -> *const u8 {
        unsafe { p.add(STR_DATA_OFF) }
    }

    #[test]
    fn a_part_reads_its_window_of_the_parent() {
        let parent = latin1(b"alpha,beta");
        let (bits, meta) = lit1(b"|");
        let r = unsafe { __torajs_split_part_concat_lit(base(parent), 6, 4, bits, meta) };
        assert_eq!(read(r), (b"beta|".to_vec(), true, 5));
        let wide = utf16(&[0x3042, 0x4E2D, 0x6587]);
        let w = unsafe { __torajs_split_part_concat_lit(base(wide), 1, 2, bits, meta) };
        assert_eq!(
            read(w),
            (vec![0x2D, 0x4E, 0x87, 0x65, b'|', 0], false, 3),
            "offset and length are code units"
        );
        for p in [parent, wide, r, w] {
            unsafe { __torajs_str_free(p) };
        }
    }

    #[test]
    fn every_part_length_lands_in_the_frame_or_on_the_heap() {
        let text: Vec<u8> = (0..90u8).map(|i| b'a' + i % 26).collect();
        let mut frame = Frame([0; STR_DATA_OFF + STR_POOL_PAYLOAD as usize]);
        let buf = frame.0.as_mut_ptr();
        let lits = [lit1(b"|"), lit1(&[0xE9]), lit1(b"12345678"), lit1(b"ab")];
        for marked in [false, true] {
            let parent = latin1(&text);
            if marked {
                mark_ascii(parent);
            }
            for (k, &(bits, meta)) in lits.iter().enumerate() {
                let lit: Vec<u8> = bits.to_le_bytes()[..[1, 1, 8, 2][k]].to_vec();
                for len in 0..=72u64 {
                    let r = unsafe {
                        __torajs_split_part_concat_lit_into(base(parent), 3, len, bits, meta, buf)
                    };
                    let mut want = text[3..3 + len as usize].to_vec();
                    want.extend_from_slice(&lit);
                    let n = want.len() as u32;
                    assert_eq!(read(r), (want, true, n), "len = {len}, lit {k}");
                    assert_eq!(r == buf, n <= STR_POOL_PAYLOAD, "len = {len}, lit {k}");
                    let ascii = marked && lit.iter().all(|b| *b < 0x80);
                    assert_eq!(is_marked_ascii(r), ascii, "len = {len}, lit {k}");
                    if r != buf {
                        unsafe { __torajs_str_free(r) };
                    }
                }
            }
            unsafe { __torajs_str_free(parent) };
        }
    }

    #[test]
    fn a_utf16_parent_or_literal_widens() {
        let mut frame = Frame([0; STR_DATA_OFF + STR_POOL_PAYLOAD as usize]);
        let buf = frame.0.as_mut_ptr();
        let wide = utf16(&[0x3042, 0x4E2D, 0x6587]);
        let (bits, meta) = lit1(b"|");
        let w = unsafe { __torajs_split_part_concat_lit_into(base(wide), 1, 2, bits, meta, buf) };
        assert_ne!(
            w, buf,
            "a Latin-1 literal on a UTF-16 part widens on the heap"
        );
        assert_eq!(read(w), (vec![0x2D, 0x4E, 0x87, 0x65, b'|', 0], false, 3));
        let (wbits, wmeta) = lit2(&[0x7C]);
        let s = unsafe { __torajs_split_part_concat_lit_into(base(wide), 1, 2, wbits, wmeta, buf) };
        assert_eq!(s, buf, "both UTF-16 and short: the frame");
        assert_eq!(read(s), (vec![0x2D, 0x4E, 0x87, 0x65, b'|', 0], false, 3));
        let parent = latin1(b"alpha,beta");
        let u =
            unsafe { __torajs_split_part_concat_lit_into(base(parent), 6, 4, wbits, wmeta, buf) };
        assert_ne!(
            u, buf,
            "a UTF-16 literal widens the Latin-1 part on the heap"
        );
        assert_eq!(
            read(u),
            (vec![b'b', 0, b'e', 0, b't', 0, b'a', 0, b'|', 0], false, 5)
        );
        for p in [wide, parent, w, u] {
            unsafe { __torajs_str_free(p) };
        }
    }
}
