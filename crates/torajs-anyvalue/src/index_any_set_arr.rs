//! The `Tag::Arr` arm of [`crate::index_any_set`]'s `recv[idx] = v`:
//! §10.4.2.1 [[DefineOwnProperty]] through OrdinarySet on an array
//! reached as an `any` value, numeric key. Pair ABI as the caller's —
//! a `tag == 4` value transfers one rc, released on every refusal.

use core::ffi::c_void;

use torajs_rc::{
    FLAG_ARR_EXOTIC_INDEX, FLAG_ARR_LENGTH_RO, FLAG_FROZEN, FLAG_NON_EXTENSIBLE, FLAG_SEALED,
};

use crate::index_any_set::drop_transferred_pair;

unsafe extern "C" {
    /// torajs-arr — kind-aware `arr[idx] = (tag, value)`; a negative
    /// index raises its RangeError.
    fn __torajs_arr_index_set(arr: *mut c_void, idx: i64, tag: u64, value: u64);
    /// torajs-arr — the element store's growing twin (§10.4.2.1: an
    /// index at or past `length` creates the element, the gap reads as
    /// holes). The cell never moves.
    fn __torajs_arr_set_any_grow(arr: *mut c_void, i: u64, tag: u64, value: u64) -> *mut u8;
    /// torajs-arr — §10.4.2.1 store refusal for one index (writable
    /// / hole-vs-extensible, integrity level folded in). Shared with
    /// the typed tier's emitted pre-store gate.
    fn __torajs_arr_index_refuses_store(arr: *const c_void, idx: u64) -> i32;
    /// torajs-throw — record a pending catchable TypeError.
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
}

/// Returns 1 = written, 0 = refused (the strict flavor has recorded
/// the TypeError).
///
/// # Safety
/// `ptr` is a live `Tag::Arr` cell; a `tag == 4` `value` is 0 or a
/// valid owned heap pointer.
pub(crate) unsafe fn arr_index_set(
    ptr: *mut c_void,
    idx: i64,
    tag: u64,
    value: u64,
    throw_on_refusal: bool,
) -> i64 {
    // §10.4.2.1 / OrdinarySetWithOwnDescriptor — a non-writable
    // own index refuses the store, and a module-strict program
    // turns that refusal into a TypeError. The element domain has
    // no per-slot attribute storage, so the flags probe folds in
    // both the defineProperty shadow and the cell's integrity
    // level; an index past the end owns nothing and falls through
    // to the growing store below. Pre-fix `Object.freeze(a)`
    // left `a[i] = v` MUTATING the frozen array (and a
    // `writable: false` index was equally writable), while
    // `Object.isFrozen` answered true.
    //
    // The probe is a cross-staticlib call, so the hot path skips
    // it on the header flags word: an
    // index can only be non-writable through a defineProperty
    // shadow (the exotic bit) or an integrity level, and a plain
    // array carries neither.
    let hflags = unsafe { (ptr.cast::<u8>().add(6) as *const u16).read() };
    // §10.4.2.1 step 1.c / §10.1.9.2 — an index PAST the length of a
    // non-extensible array, or of one whose length is not writable
    // (step 1.c.ii), is refused before the element domain is asked
    // (pre-fix it fell through to the kernel's RangeError, which no
    // goal may discard).
    let past_end = idx >= 0
        && hflags & (FLAG_FROZEN | FLAG_SEALED | FLAG_NON_EXTENSIBLE | FLAG_ARR_LENGTH_RO) != 0
        && (idx as u64)
            >= unsafe {
                ptr.cast::<u8>()
                    .add(crate::index_any::MIRROR_ARR_LEN_OFF)
                    .cast::<u64>()
                    .read()
            };
    if past_end
        || (idx >= 0
            && hflags & (FLAG_ARR_EXOTIC_INDEX | FLAG_FROZEN | FLAG_SEALED | FLAG_NON_EXTENSIBLE)
                != 0
            && unsafe { __torajs_arr_index_refuses_store(ptr, idx as u64) } != 0)
    {
        unsafe {
            drop_transferred_pair(tag, value);
            if throw_on_refusal {
                __torajs_throw_type_error(c"Attempted to assign to readonly property.".as_ptr());
            }
        }
        return 0;
    }
    // the keyed string spelling (`a["3"] = v`) already grows the
    // same way; a typed element block behind the any view appends
    // or hole-fills in its own kind
    if idx >= 0 {
        unsafe { __torajs_arr_set_any_grow(ptr, idx as u64, tag, value) };
    } else {
        unsafe { __torajs_arr_index_set(ptr, idx, tag, value) };
    }
    1
}
