//! The slot hole of an `Array<Any>` cell: the element slot holds the
//! reserved word `0` and the header carries `FLAG_ARR_ANY_HOLEY`. Every
//! hole an Any cell gains (a length grow, the gap of a past-the-end
//! write or define, a splice tail under a read-only length, a delete)
//! takes this form; a typed cell keeps the shadow entry, whose slot word
//! cannot say absent.

use core::ffi::c_void;

use crate::layout::{ARR_CAP_OFF, arr_data};

unsafe extern "C" {
    fn __torajs_value_drop_heap(p: *mut c_void);
    fn __torajs_dynobj_has(dynobj: *const c_void, key: *const c_void) -> i32;
    fn __torajs_dynobj_delete(dynobj: *mut c_void, key: *const c_void) -> i32;
}

/// Write the hole word over `arr[from .. to)` and raise HOLEY. The words
/// there are overwritten unread: each caller holds them owning nothing
/// (a fresh slot, one a shrink already released, one whose reference
/// moved elsewhere, a pushed `undefined`).
///
/// # Safety
/// `arr` is a live `FLAG_ARR_ANY` cell with `to <= cap`.
pub(crate) unsafe fn write_slot_holes_raw(arr: *mut u8, from: u64, to: u64) {
    unsafe {
        debug_assert!(
            (*(arr as *const torajs_rc::HeapHeader)).flags & torajs_rc::FLAG_ARR_ANY != 0
        );
        debug_assert!(to <= *(arr.add(ARR_CAP_OFF) as *const u32) as u64);
        if from >= to {
            return;
        }
        let slots = arr_data(arr);
        for i in from..to {
            *(slots.add(i as usize * 8) as *mut u64) = 0;
        }
        crate::exotic_seam::__torajs_arr_flag_any_holey(arr as *mut c_void);
    }
}

/// The gap `[from, to)` a past-the-end define just filled with pushed
/// `undefined` words: slot holes on an Any cell, marked holes on a
/// typed one.
///
/// # Safety
/// `arr` is a live `Tag::Arr` cell with `to <= len`.
pub(crate) unsafe fn mark_gap_holes(arr: *mut c_void, from: u64, to: u64) {
    unsafe {
        if crate::define::header_flags(arr) & torajs_rc::FLAG_ARR_ANY != 0 {
            write_slot_holes_raw(arr.cast(), from, to);
        } else {
            crate::define_hole::mark_hole_range(arr, from, to);
        }
    }
}

/// Make `dst[idx]` of a copy product a slot hole. `dst_owns` says the
/// copy moved the word's reference into `dst` (released here); otherwise
/// the word is still the source's, and its stake is taken only after the
/// kernel returns, from what the slot then holds.
///
/// # Safety
/// `dst` is a live `FLAG_ARR_ANY` cell with `idx < cap`.
pub(crate) unsafe fn copied_slot_hole(dst: *mut u8, idx: u64, dst_owns: bool) {
    unsafe {
        if dst_owns {
            __torajs_value_drop_heap(*(arr_data(dst).add(idx as usize * 8) as *const *mut c_void));
        }
        write_slot_holes_raw(dst, idx, idx + 1);
    }
}

/// §10.4.2 [[Delete]] of a present, configurable index of an Any cell:
/// the index's shadow entry (an accessor pair, non-default attributes)
/// goes, the slot's word is released (a plain value, or the product an
/// accessor read cached there) and the slot becomes a hole.
///
/// # Safety
/// `arr` is a live `FLAG_ARR_ANY` cell, `idx` a materialized index below
/// its length, `key` that index's canonical key.
pub(crate) unsafe fn delete_to_slot_hole(arr: *mut c_void, key: *mut c_void, idx: u64) {
    unsafe {
        if crate::define::header_flags(arr) & torajs_rc::FLAG_ARR_EXOTIC_INDEX != 0 {
            let props = *crate::define::props_slot(arr);
            if !props.is_null() && __torajs_dynobj_has(props, key) != 0 {
                __torajs_dynobj_delete(props, key);
            }
        }
        let slot = arr_data(arr.cast()).add(idx as usize * 8) as *mut *mut c_void;
        __torajs_value_drop_heap(*slot);
        write_slot_holes_raw(arr.cast(), idx, idx + 1);
    }
}
