//! `Array.prototype.sort` over a TYPED cell that carries holes —
//! §23.1.3.30 SortIndexedProperties with holes skipped.
//!
//! A typed cell's hole is a shadow mark over a slot word (the F64
//! undefined sentinel, a NULL pointer); the fast sorts permute slot
//! words and leave the marks where they were, so a present element
//! ended up hidden under a hole. The spec collects the present
//! indexes, sorts them (undefined after every value, never passed to
//! the comparator), writes them back from index 0 and deletes the
//! rest — so the holes all end up at the tail.
//!
//! This kernel does exactly that through the sort list
//! ([`crate::sort_list`]): the present elements are read into a list
//! the comparator cannot reach, the list is sorted through the
//! any-receiver comparator (which reboxes per the cell's element
//! kind), then written back from index 0 and the rest deleted. A
//! comparator that throws leaves the array as it left it — the spec
//! throws before its first Set. A typed cell holds no accessor index
//! (`define_index_accessor` refuses one).

use core::ffi::c_void;

use crate::layout::{ARR_LEN_OFF, arr_data};

/// Sort a typed `arr` whose holes are marked. The caller has run the
/// frozen guard and marked the cell's element kind; `(cb_env,
/// cb_entry, has_cb)` is [`crate::sort::__torajs_arr_any_sort`]'s
/// callback contract.
///
/// # Safety
/// `arr` is a live typed `Tag::Arr` cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_sort_typed_holes(
    arr: *mut u8,
    cb_env: *mut c_void,
    cb_entry: u64,
    has_cb: i64,
) {
    unsafe {
        let len = *(arr.add(ARR_LEN_OFF) as *const u64);
        let list = crate::sort_list::__torajs_arr_sort_stage(arr);
        if list.is_null() {
            return;
        }
        let present = *(list.add(ARR_LEN_OFF) as *const u64) as usize;
        let slots = arr_data(list) as *mut u64;
        crate::sort::any_sort_slots(list, slots, present, cb_env, cb_entry, has_cb);
        if __torajs_throw_check() != 0 {
            __torajs_value_drop_heap(list.cast());
            return;
        }
        crate::sort_list::__torajs_arr_sort_write_back(arr, list, len as i64);
    }
}

unsafe extern "C" {
    /// torajs-throw — pending-throw probe (the comparator's).
    fn __torajs_throw_check() -> i64;
    /// Cross-tier — universal NaN-box-safe heap dropper.
    fn __torajs_value_drop_heap(p: *mut c_void);
}
