//! `__torajs_str_assign_view` — a string slot overwritten by a Substr
//! view (`last = parts[i].trim()`), where the caller hands over the
//! slot's old value and stores the answer.
//!
//! A slot typed `string` holds an owned Str, so the view's code units
//! have to land in a cell of their own. The plain sequence is a fresh
//! cell for the copy and a release of the old one: an allocation and a
//! free per store, which on a loop that keeps overwriting the same slot
//! with short fields is most of the work.
//!
//! When nobody else holds the old cell, it can take the copy itself —
//! the same uniqueness gate [`crate::append`] writes into the slack
//! under (Swift's `isKnownUniquelyReferenced`). The store releases the
//! old value either way; reusing its block is that release followed by
//! an allocation that hands the same block straight back.
//!
//! The block has to keep answering for its own size: `free` reads it
//! back from the header, from the recorded capacity on an appended-to
//! cell and from the pool class otherwise, where a block the pool
//! cannot take is freed at the class size the new length implies. So a
//! pooled block only takes a payload of its own class, and an
//! appended-to one anything within its capacity.

use torajs_rc::HeapHeader;

use crate::append::is_solely_ours;
use crate::copy::{SHORT_MAX, copy_short};
use crate::layout::{
    STR_DATA_OFF, STR_FLAG_HAS_CAPACITY, STR_FLAG_IS_ASCII, STR_FLAG_IS_LATIN1, STR_LEN_OFF,
    STR_PAD_OFF, pool_class_of,
};
use crate::pool::tag_class;
use crate::str_drop::__torajs_str_drop;
use crate::substr_methods::{__torajs_substr_to_owned, substr_parent, substr_view};
use crate::undef_sentinel::is_substr_undef;

/// The value of a string slot after `slot = v`, given the slot's old
/// value `old` (whose reference the caller hands over) and a borrowed
/// view `v`. Answers an owned refcount-1 Str; the answer is `old` itself
/// when the copy was written over it.
///
/// # Safety
///
/// `old` is null or a valid Str heap block (a view, a literal or an
/// owned cell) the caller owns one reference to; `v` is a valid Substr
/// whose parent is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_assign_view(old: *mut u8, v: *const u8) -> *mut u8 {
    if !old.is_null() && unsafe { overwrite(old, v) } {
        return old;
    }
    unsafe { assign_fresh(old, v) }
}

/// [`__torajs_str_assign_view`] past its in-place shortcut: a fresh
/// cell for the view, then the old value released.
#[inline(never)]
unsafe fn assign_fresh(old: *mut u8, v: *const u8) -> *mut u8 {
    let owned = unsafe { __torajs_substr_to_owned(v) } as *mut u8;
    unsafe { __torajs_str_drop(old) };
    owned
}

/// Write `v`'s code units over `old` when that is all the store takes:
/// `old` is a plain cell nobody else holds, of the view's width, not
/// the view's own parent, and its block holds the payload. Answers
/// whether it did; on `false` nothing was touched.
///
/// # Safety
///
/// Same contract as [`__torajs_str_assign_view`], with `old` non-null.
#[inline(always)]
unsafe fn overwrite(old: *mut u8, v: *const u8) -> bool {
    // SAFETY: caller's contract is a valid Str block at `old`.
    let header = unsafe { &*(old as *const HeapHeader) };
    let flags = header.flags;
    if !unsafe { is_solely_ours(header) } || is_substr_undef(v) {
        return false;
    }
    let parent = unsafe { substr_parent(v) };
    // a view of `old` reads the payload this would write
    if core::ptr::eq(parent, old) {
        return false;
    }
    let parent_flags = unsafe { &*(parent as *const HeapHeader) }.flags;
    if (flags ^ parent_flags) & STR_FLAG_IS_LATIN1 != 0 {
        return false;
    }
    let (payload, cu_len, _) = unsafe { substr_view(v) };
    let need = payload.len();
    if need > SHORT_MAX || !unsafe { holds(old, flags, need as u32) } {
        return false;
    }
    unsafe {
        copy_short(old.add(STR_DATA_OFF), payload.as_ptr(), need);
        (old.add(STR_LEN_OFF) as *mut u32).write(cu_len as u32);
        // a view of an ASCII parent is ASCII; of any other, unknown
        (*(old as *mut HeapHeader)).flags =
            (flags & !STR_FLAG_IS_ASCII) | (parent_flags & STR_FLAG_IS_ASCII);
    }
    true
}

/// Whether the plain cell at `p` can hold `need` payload bytes without
/// changing the size `free` will hand back for it (module doc).
///
/// # Safety
///
/// `p` is a valid owned Str block whose header flags are `flags`.
#[inline(always)]
unsafe fn holds(p: *const u8, flags: u16, need: u32) -> bool {
    // SAFETY: every alloc site writes the slot (see `STR_PAD_OFF`).
    let slot = unsafe { (p.add(STR_PAD_OFF) as *const u32).read() };
    if flags & STR_FLAG_HAS_CAPACITY != 0 {
        return need <= slot;
    }
    matches!((tag_class(slot), pool_class_of(need)), (Some(a), Some(b)) if a == b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{__torajs_str_free, StrBlock};
    use crate::layout::{STR_POOL_PAYLOADS, byte_capacity};
    use alloc::vec::Vec;
    use torajs_rc::FLAG_STATIC_LITERAL;

    fn latin1(payload: &[u8]) -> *mut u8 {
        let mut b = StrBlock::alloc_with_encoding(payload.len() as u32, true);
        let dst = unsafe { b.as_bytes_mut(payload.len() as u32) };
        dst.copy_from_slice(payload);
        b.into_raw()
    }

    fn utf16(units: &[u16]) -> *mut u8 {
        let length = units.len() as u32;
        let mut b = StrBlock::alloc_with_encoding(length, false);
        let dst = unsafe { b.as_bytes_mut(length * 2) };
        for (i, &u) in units.iter().enumerate() {
            dst[i * 2..i * 2 + 2].copy_from_slice(&u.to_le_bytes());
        }
        b.into_raw()
    }

    fn text(p: *const u8) -> Vec<u8> {
        let length = unsafe { (p.add(STR_LEN_OFF) as *const u32).read() };
        let is_latin1 = unsafe { &*(p as *const HeapHeader) }.flags & STR_FLAG_IS_LATIN1 != 0;
        let bytes = byte_capacity(length, is_latin1) as usize;
        unsafe { core::slice::from_raw_parts(p.add(STR_DATA_OFF), bytes) }.to_vec()
    }

    fn view(parent: *mut u8, offset: u64, len: u64) -> [u64; 4] {
        [
            (FLAG_STATIC_LITERAL as u64) << 48,
            len,
            parent as u64,
            offset,
        ]
    }

    fn assign(old: *mut u8, v: &[u64; 4]) -> *mut u8 {
        unsafe { __torajs_str_assign_view(old, v.as_ptr() as *const u8) }
    }

    #[test]
    fn a_sole_cell_of_the_same_class_takes_the_copy() {
        let parent = latin1(b"  alpha , beta ");
        let old = latin1(b"zeta");
        let out = assign(old, &view(parent, 2, 5));
        assert_eq!(out, old);
        assert_eq!(text(out), b"alpha");
        let out = assign(out, &view(parent, 10, 4));
        assert_eq!(out, old);
        assert_eq!(text(out), b"beta");
        unsafe { __torajs_str_free(out) };
        unsafe { __torajs_str_free(parent) };
    }

    #[test]
    fn a_shared_cell_is_left_alone() {
        let parent = latin1(b"alpha");
        let old = latin1(b"zeta");
        unsafe { (*(old as *mut HeapHeader)).refcount = 2 };
        let out = assign(old, &view(parent, 0, 5));
        assert_ne!(out, old);
        assert_eq!(text(out), b"alpha");
        assert_eq!(text(old), b"zeta");
        assert_eq!(unsafe { &*(old as *const HeapHeader) }.refcount, 1);
        for p in [out, old, parent] {
            unsafe { __torajs_str_free(p) };
        }
    }

    #[test]
    fn a_payload_of_another_class_takes_a_fresh_cell() {
        let long = [b'x'; 20];
        let parent = latin1(&long);
        let old = latin1(b"zeta");
        assert!(STR_POOL_PAYLOADS[0] < 20);
        let out = assign(old, &view(parent, 0, 20));
        assert_ne!(out, old);
        assert_eq!(text(out), long);
        unsafe { __torajs_str_free(out) };
        unsafe { __torajs_str_free(parent) };
    }

    #[test]
    fn a_view_of_the_old_cell_itself_copies() {
        let old = latin1(b"abcdef");
        let out = assign(old, &view(old, 2, 3));
        assert_ne!(out, old);
        assert_eq!(text(out), b"cde");
        unsafe { __torajs_str_free(out) };
    }

    #[test]
    fn a_wider_parent_takes_a_fresh_cell() {
        let parent = utf16(&[0x61, 0x4E2D]);
        let old = latin1(b"zeta");
        let out = assign(old, &view(parent, 0, 2));
        assert_ne!(out, old);
        assert_eq!(text(out), [0x61, 0x00, 0x2D, 0x4E]);
        unsafe { __torajs_str_free(out) };
        unsafe { __torajs_str_free(parent) };
    }

    #[test]
    fn the_ascii_mark_follows_the_parent() {
        let parent = latin1(b"abc");
        let old = latin1(b"xy");
        unsafe { (*(old as *mut HeapHeader)).flags |= STR_FLAG_IS_ASCII };
        let out = assign(old, &view(parent, 0, 3));
        assert_eq!(out, old);
        assert_eq!(
            unsafe { &*(out as *const HeapHeader) }.flags & STR_FLAG_IS_ASCII,
            0
        );
        unsafe { __torajs_str_free(out) };
        unsafe { __torajs_str_free(parent) };
    }
}
