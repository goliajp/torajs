//! RFC 20260721-typed-grow-on-write — typed-block index writes past
//! the end grow-as-holes (split out of `grow.rs`, file-size hard
//! limit).
//!
//! `a[i] = v` on a typed block with `i >= len` grows per ES
//! §10.4.2.1 OrdinarySet on an array index: the `[len, i)` gap
//! zero-fills and HOLE-marks (undefined-reading slots that are not
//! own properties — same shadow representation the `arr.length = N`
//! grow of 刀 5 G3 ships), `i` itself becomes a real own property,
//! `len = i + 1`. The static typed lane calls the
//! [`__torajs_arr_typed_set_grow`] kernel from its OOB arm; the
//! `any[]`-view lane reaches [`typed_grow_store`] through
//! `any_typed_bridge::typed_set_grow` after its kind coercion.

use core::ffi::c_void;

use crate::grow::{grow_data_buffer, grown_cap};
use crate::layout::{ARR_CAP_OFF, ARR_LEN_OFF, arr_data};

/// Offset of the `head_offset` u32 (T-13.5 deque packed cap + head).
const ARR_HEAD_OFF: usize = ARR_CAP_OFF + 4;

unsafe extern "C" {
    /// Cross-tier — torajs-throw catchable RangeError (returns
    /// normally; the caller's `emit_throw_check` propagates).
    fn __torajs_throw_range_error(msg: *const u8);

    /// Cross-tier — torajs-throw catchable TypeError (returns normally).
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);

    /// Cross-tier — universal heap value dropper (NaN-box safe; the
    /// cell gate skips immediates).
    fn __torajs_value_drop_heap(p: *mut c_void);
}

/// The raw slot word a hole of a typed cell of element kind `kind`
/// holds: an f64 slot takes the undefined sentinel NaN, which every
/// typed f64 read already answers as `undefined` and which arithmetic
/// turns into the default NaN — ToNumber(undefined); a boolean slot
/// takes [`BOOL_HOLE_WORD`]. Every other kind
/// has no such word and keeps 0 (the pointer kinds read a NULL slot as
/// a hole; the integer kinds cannot spell one yet). The compiler
/// passes the same word from the element's static type
/// (`ssa_lower_index_undef::typed_hole_raw`).
pub(crate) fn typed_hole_raw(kind: u16) -> u64 {
    match kind {
        torajs_rc::ARR_KIND_F64 => torajs_rc::F64_UNDEF_SENTINEL_BITS,
        torajs_rc::ARR_KIND_BOOL => BOOL_HOLE_WORD,
        _ => 0,
    }
}

/// The word a hole of a boolean element holds — neither 0 nor 1.
pub(crate) const BOOL_HOLE_WORD: u64 = 2;

/// Grow a typed block to hold a store at index `i >= len`: compact
/// the deque head, grow the data buffer (2× amortized, matching
/// `__torajs_arr_set_any_grow`, so an index-append loop stays O(1)
/// amortized), fill the `[len, i)` gap with `hole`, store `raw` at
/// `i`, set `len = i + 1`, and mark the gap indexes HOLES (§10.4.2.1 —
/// the grown slots are not own properties; `i` itself IS, so it stays
/// unmarked and a plain append pays no shadow cost).
pub(crate) unsafe fn typed_grow_store(arr: *mut u8, i: u64, raw: u64, hole: u64) {
    unsafe {
        let old = *(arr.add(ARR_LEN_OFF) as *const u64);
        let head = *(arr.add(ARR_HEAD_OFF) as *const u32) as usize;
        if head > 0 {
            let data = arr_data(arr);
            core::ptr::copy(data.add(head * 8), data, old as usize * 8);
            *(arr.add(ARR_HEAD_OFF) as *mut u32) = 0;
        }
        let cap = *(arr.add(ARR_CAP_OFF) as *const u32) as u64;
        if cap < i + 1 {
            grow_data_buffer(arr, grown_cap(cap).max(i + 1));
        }
        let slots = arr_data(arr);
        for k in old..i {
            *(slots.add(k as usize * 8) as *mut u64) = hole;
        }
        *(slots.add(i as usize * 8) as *mut u64) = raw;
        *(arr.add(ARR_LEN_OFF) as *mut u64) = i + 1;
        crate::define_hole::mark_hole_range(arr as *mut c_void, old, i);
    }
}

/// The typed-tier `arr[i] = v` OOB arm (replaces the bug-327 C3 loud
/// rejector): grow-as-holes + store, the typed twin of
/// `__torajs_arr_set_any_grow`'s grow path. `v` is the raw 8-byte
/// slot value (f64 bit-punned, heap cell transferred — the slot
/// takes the caller's +1; a reject arm drops it for HEAP-kind
/// elements so the stake never leaks). `hole` is the raw word the gap
/// below `i` takes ([`typed_hole_raw`] of the element type).
///
/// - a non-extensible array (`preventExtensions` / `seal` /
///   `freeze`) — every such index is a new property, which
///   OrdinarySet refuses (§10.1.9.2 step 3 via CreateDataProperty):
///   a TypeError, checked before the two below because it holds for
///   any key.
/// - `i < 0` — RangeError (a negative index is a string-keyed
///   property per ES; that lane is a recorded boundary).
/// - `i >= ARR_DENSE_LIMIT` — RangeError, same sparse-storage
///   message as the Array<Any> lane (one red family for the G4 RFC).
///
/// # Safety
/// `arr` is a valid non-Any typed array heap pointer; caller checks
/// for a pending throw after return.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_typed_set_grow(arr: *mut u8, i: i64, v: i64, hole: i64) {
    unsafe {
        if refuses_new_index(arr) {
            if (*(arr as *const torajs_rc::HeapHeader)).arr_elem_kind() == torajs_rc::ARR_KIND_HEAP
            {
                __torajs_value_drop_heap(v as *mut c_void);
            }
            __torajs_throw_type_error(c"Attempted to assign to readonly property.".as_ptr());
            return;
        }
        typed_set_grow(arr, i, v, hole);
    }
}

/// [`__torajs_arr_typed_set_grow`] for sloppy code, which discards a
/// refused [[Set]] (§13.15.2): on a non-extensible array it stores
/// nothing, keeps `v` (whether the caller's stake is released depends
/// on who else holds the assignment's value) and answers 1; otherwise
/// it is the strict kernel and answers 0.
///
/// # Safety
/// As [`__torajs_arr_typed_set_grow`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_typed_set_grow_soft(
    arr: *mut u8,
    i: i64,
    v: i64,
    hole: i64,
) -> i64 {
    unsafe {
        if refuses_new_index(arr) {
            return 1;
        }
        typed_set_grow(arr, i, v, hole);
    }
    0
}

/// Whether [[DefineOwnProperty]] refuses an index at or past the end:
/// a non-extensible array has no new property to add, and one whose
/// `length` is not writable cannot grow it (§10.4.2.1 step 1.f).
///
/// # Safety
/// `arr` is a live heap cell.
unsafe fn refuses_new_index(arr: *mut u8) -> bool {
    let locked = torajs_rc::FLAG_NON_EXTENSIBLE | torajs_rc::FLAG_ARR_LENGTH_RO;
    unsafe { (*(arr as *const torajs_rc::HeapHeader)).flags & locked != 0 }
}

unsafe fn typed_set_grow(arr: *mut u8, i: i64, v: i64, hole: i64) {
    unsafe {
        let is_heap_kind =
            (*(arr as *const torajs_rc::HeapHeader)).arr_elem_kind() == torajs_rc::ARR_KIND_HEAP;
        if i < 0 {
            if is_heap_kind {
                __torajs_value_drop_heap(v as *mut c_void);
            }
            __torajs_throw_range_error(
                c"negative array index write (string-keyed element properties are not yet supported)"
                    .as_ptr().cast(),
            );
            return;
        }
        if i as u64 >= crate::any::ARR_DENSE_LIMIT {
            if is_heap_kind {
                __torajs_value_drop_heap(v as *mut c_void);
            }
            __torajs_throw_range_error(
                c"array index beyond the dense-storage limit (sparse arrays are not yet supported)"
                    .as_ptr()
                    .cast(),
            );
            return;
        }
        typed_grow_store(arr, i as u64, v as u64, hole as u64);
    }
}
