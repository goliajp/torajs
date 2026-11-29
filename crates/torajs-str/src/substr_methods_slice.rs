//! View-slice family Substr methods split from `substr_methods.rs`
//! (rotation 119 chunk 9, file-size decomp — parent 499 → ~415, back
//! under 460 soft-warn margin).
//!
//! Three cousin functions that mint a fresh Substr view on the SAME
//! root parent (drop chain stays depth-1) from an existing Substr
//! receiver:
//!
//! - `__torajs_substr_slice(v, start, end)` — ES §22.1.3.29 negative-
//!   wrap + clamp.
//! - `__torajs_substr_index_view(v, i)` — ES §10.4.3 [[Get]] on a JS
//!   code-unit index, out-of-range → immortal Substr undef sentinel.
//! - `__torajs_substr_substring(v, start, end)` — ES §22.1.3.32
//!   clamp + swap (no negative-wrap).

use core::ffi::c_void;

use crate::substr::__torajs_substr_create;

use super::substr_methods::{substr_len, substr_offset, substr_parent};

/// The header flags of a view written into a caller's stack record.
const STACK_VIEW_FLAGS: u16 = (torajs_abi::str::STACK_VIEW_HEADER >> 48) as u16;

/// `substr.slice(start, end)` per ES §22.1.3.29: negative args wrap
/// to `len + arg`, clamp to `[0, len]`, `start > end` collapses to
/// empty.
///
/// # Safety
/// `v` is a live `*const Substr`. Returned pointer is a fresh Substr
/// (rc=1) referencing the SAME root parent.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_substr_slice(v: *const u8, start: i64, end: i64) -> *mut c_void {
    let cu_len = unsafe { substr_len(v) } as i64;
    let mut s = if start < 0 { cu_len + start } else { start };
    let mut e = if end < 0 { cu_len + end } else { end };
    if s < 0 {
        s = 0;
    }
    if e < 0 {
        e = 0;
    }
    if s > cu_len {
        s = cu_len;
    }
    if e > cu_len {
        e = cu_len;
    }
    if s > e {
        s = e;
    }
    let parent = unsafe { substr_parent(v) };
    let v_off = unsafe { substr_offset(v) };
    unsafe { __torajs_substr_create(parent as *mut c_void, v_off + s as u64, (e - s) as u64) }
}

/// `v[i]` — Substr INDEX read (ES §10.4.3 [[Get]]). Unlike the
/// slice family (which clamps OOB to an empty view), an
/// out-of-range index answers JS `undefined` — the immortal
/// Substr-shaped sentinel. A sentinel receiver propagates itself
/// (deref-safe; the spec TypeError guard face is ledgered
/// separately). In-range reads mint a fresh 1-code-unit view on
/// the same root parent, exactly like `substr_slice(v, i, i+1)`.
///
/// # Safety
/// `v` is a live `*const Substr` or the Substr sentinel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_substr_index_view(v: *const u8, i: i64) -> *mut u8 {
    if crate::undef_sentinel::is_substr_undef(v) {
        return crate::undef_sentinel::substr_undef_ptr();
    }
    let cu_len = unsafe { substr_len(v) } as i64;
    if i < 0 || i >= cu_len {
        return crate::undef_sentinel::substr_undef_ptr();
    }
    let parent = unsafe { substr_parent(v) };
    let v_off = unsafe { substr_offset(v) };
    unsafe { __torajs_substr_create(parent as *mut c_void, v_off + i as u64, 1) as *mut u8 }
}

/// `substr.substring(start, end)` — clamps + swaps (no wrap on
/// negatives unlike slice).
///
/// `start` / `end` are JS code-unit indices.
///
/// # Safety
/// `v` is a live `*const Substr`. Returned pointer is a fresh
/// Substr (rc=1) referencing the SAME root parent.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_substr_substring(
    v: *const u8,
    start: i64,
    end: i64,
) -> *mut c_void {
    let cu_len = unsafe { substr_len(v) } as i64;
    let mut start = start.max(0);
    let mut end = end.max(0);
    if start > cu_len {
        start = cu_len;
    }
    if end > cu_len {
        end = cu_len;
    }
    if start > end {
        core::mem::swap(&mut start, &mut end);
    }
    let parent = unsafe { substr_parent(v) };
    let v_off = unsafe { substr_offset(v) };
    unsafe {
        __torajs_substr_create(
            parent as *mut c_void,
            v_off + start as u64,
            (end - start) as u64,
        )
    }
}

/// A second holder's stake on a view. An inline view's storage belongs
/// to its split block, and a stack view's to its caller's frame (the
/// next part of a split loop overwrites it); a refcount taken on either
/// is never read by its drop, so the holder gets a standalone view of
/// the same text instead (it shares the root parent, as the other
/// functions here do). Any other view — standalone, or the immortal
/// sentinel — is shared by one refcount.
///
/// # Safety
/// `v` is null or a live `*const Substr`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_substr_share(v: *mut c_void) -> *mut c_void {
    if v.is_null() {
        return v;
    }
    let flags = unsafe { (*(v as *const torajs_rc::HeapHeader)).flags };
    // the undefined sentinel carries a stack view's flags and is told
    // apart by identity
    let borrowed = flags & crate::substr::FLAG_SUBSTR_INLINE != 0
        || (flags & STACK_VIEW_FLAGS == STACK_VIEW_FLAGS
            && !crate::undef_sentinel::is_substr_undef(v as *const u8));
    if borrowed {
        let p = v as *const u8;
        return unsafe {
            __torajs_substr_create(
                substr_parent(p) as *mut c_void,
                substr_offset(p),
                substr_len(p),
            )
        };
    }
    unsafe { torajs_rc::__torajs_rc_inc(v) };
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{__torajs_str_free, StrBlock};
    use crate::substr::{__torajs_substr_drop, FLAG_SUBSTR_INLINE};
    use torajs_rc::HeapHeader;

    fn latin1(payload: &[u8]) -> *mut u8 {
        let mut b = StrBlock::alloc_with_encoding(payload.len() as u32, true);
        let dst = unsafe { b.as_bytes_mut(payload.len() as u32) };
        dst.copy_from_slice(payload);
        b.into_raw()
    }

    fn header(p: *const u8) -> HeapHeader {
        unsafe { (p as *const HeapHeader).read() }
    }

    #[test]
    fn a_stack_view_is_shared_as_a_standalone_view() {
        let parent = latin1(b"ab,cd");
        let rec: [u64; 4] = [torajs_abi::str::STACK_VIEW_HEADER, 2, parent as u64, 3];
        let v = rec.as_ptr() as *mut c_void;
        let s = unsafe { __torajs_substr_share(v) } as *const u8;
        assert_ne!(s, v as *const u8, "the holder does not keep the record");
        assert_eq!(header(s).refcount, 1);
        assert_eq!(header(s).flags & FLAG_SUBSTR_INLINE, 0);
        assert_eq!(unsafe { substr_parent(s) }, parent);
        assert_eq!(unsafe { substr_offset(s) }, 3);
        assert_eq!(unsafe { substr_len(s) }, 2);
        assert_eq!(header(parent).refcount, 2, "the view holds the parent");
        unsafe { __torajs_substr_drop(s as *mut c_void) };
        assert_eq!(header(parent).refcount, 1);
        unsafe { __torajs_str_free(parent) };
    }

    #[test]
    fn the_undefined_sentinel_is_shared_as_itself() {
        let u = crate::undef_sentinel::substr_undef_ptr() as *mut c_void;
        let flags = header(u as *const u8).flags;
        assert_eq!(flags & STACK_VIEW_FLAGS, STACK_VIEW_FLAGS);
        assert_eq!(unsafe { __torajs_substr_share(u) }, u);
    }

    #[test]
    fn a_standalone_view_is_shared_by_one_refcount() {
        let parent = latin1(b"hello");
        let v = unsafe { __torajs_substr_create(parent as *mut c_void, 1, 3) };
        assert_eq!(unsafe { __torajs_substr_share(v) }, v);
        assert_eq!(header(v as *const u8).refcount, 2);
        unsafe { __torajs_substr_drop(v) };
        unsafe { __torajs_substr_drop(v) };
        unsafe { __torajs_str_free(parent) };
    }
}
