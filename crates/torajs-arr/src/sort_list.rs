//! `Array.prototype.sort` when the sort runs user code — §23.1.3.30
//! SortIndexedProperties: the present elements are read into a list
//! that user code cannot reach, the list is sorted, and only after the
//! last compare are its values `Set` back at `[0, itemCount)` and the
//! indexes `[itemCount, len)` deleted.
//!
//! A comparator (or an element's `toString`) may pop, push, truncate
//! or re-sort the receiver. Sorting the receiver's own slots in place
//! then moves elements that were already released, writes into a
//! buffer a push replaced, or duplicates one element over another.
//! Here the sort kernels only ever touch the list.
//!
//! The list is a fresh cell of the receiver's element layout holding
//! one reference per heap element ([`__torajs_arr_sort_stage`]);
//! [`__torajs_arr_sort_write_back`] consumes it.

use core::ffi::c_void;

use torajs_rc::{
    ARR_ELEM_KIND_MASK, ARR_KIND_HEAP, ARR_KIND_UNSET, FLAG_ARR_ANY, FLAG_ARR_ANY_HOLEY,
    FLAG_ARR_EXOTIC_INDEX, FLAG_ARR_LENGTH_RO, FLAG_FROZEN, FLAG_NON_EXTENSIBLE, FLAG_SEALED,
    HeapHeader,
};

use crate::layout::{ARR_HEAD_OFF, ARR_LEN_OFF, arr_data};

unsafe extern "C" {
    /// Cross-tier — torajs-rc. NaN-box-safe refcount bump (no-ops for
    /// non-cell bit patterns and NULL).
    fn __torajs_rc_inc(p: *mut c_void);
    /// Cross-tier — universal NaN-box-safe heap dropper.
    fn __torajs_value_drop_heap(p: *mut c_void);
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
    fn __torajs_throw_check() -> i64;
}

/// Pointer to logical slot `i` of `arr` (head folded in).
#[inline]
unsafe fn slot(arr: *const u8, i: u64) -> *mut u64 {
    unsafe {
        let head = *(arr.add(ARR_HEAD_OFF) as *const u32) as u64;
        arr_data(arr).add(((head + i) as usize) * 8) as *mut u64
    }
}

#[inline]
unsafe fn len_of(arr: *const u8) -> u64 {
    unsafe { *(arr.add(ARR_LEN_OFF) as *const u64) }
}

#[inline]
unsafe fn flags_of(arr: *const u8) -> u16 {
    unsafe { (*(arr as *const HeapHeader)).flags }
}

/// Whether the slots of `arr` carry references the list must share.
unsafe fn holds_refs(arr: *const u8) -> bool {
    unsafe {
        let h = &*(arr as *const HeapHeader);
        h.flags & FLAG_ARR_ANY != 0 || h.arr_elem_kind() == ARR_KIND_HEAP
    }
}

/// Read the present elements of `arr` into a fresh dense list of the
/// same element layout, one reference per heap element: the §23.1.3.30
/// step 5 `SortIndexedProperties` read with holes skipped. A typed cell
/// must have its element kind marked (the list's references and its
/// release follow it); an unmarked one with elements records a
/// TypeError and answers NULL. A split product's inline views are made
/// owned strings first, in the receiver too, because the sorted values
/// are written back into it.
///
/// # Safety
/// `arr` is a live `Tag::Arr` cell whose slots are 8 bytes wide.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_sort_stage(arr: *mut u8) -> *mut u8 {
    unsafe {
        let len = len_of(arr);
        let flags = flags_of(arr);
        let any = flags & FLAG_ARR_ANY != 0;
        if !any && len > 0 && (*(arr as *const HeapHeader)).arr_elem_kind() == ARR_KIND_UNSET {
            __torajs_throw_type_error(
                c"Array.prototype.sort reached an array whose element kind is unknown".as_ptr(),
            );
            return core::ptr::null_mut();
        }
        if !any && (*(arr as *const HeapHeader)).arr_elem_kind() == ARR_KIND_HEAP {
            crate::substr_materialize::__torajs_arr_substr_materialize_owned(arr.cast());
        }
        let list = if any {
            crate::alloc_any::__torajs_arr_alloc_any(len)
        } else {
            // the kind bits are copied whole: on a typed cell bit 11 is
            // a kind bit, which the derive-copy helper clears
            let p = crate::slice::arr_alloc_fresh(0, len);
            *(p.add(6) as *mut u16) = flags & ARR_ELEM_KIND_MASK;
            p
        };
        let refs = holds_refs(arr);
        let exotic = flags & FLAG_ARR_EXOTIC_INDEX != 0;
        // an any cell's slot hole is the slot word 0
        let holey = any && flags & FLAG_ARR_ANY_HOLEY != 0;
        let mut n = 0u64;
        for i in 0..len {
            if exotic && crate::define_hole::__torajs_arr_has_index(arr.cast(), i as i64) == 0 {
                continue;
            }
            let w = *slot(arr, i);
            if holey && w == 0 {
                continue;
            }
            if refs {
                __torajs_rc_inc(w as *mut c_void);
            }
            *slot(list, n) = w;
            n += 1;
        }
        *(list.add(ARR_LEN_OFF) as *mut u64) = n;
        list
    }
}

/// The §23.1.3.30 write-back of a sorted `list` (from
/// [`__torajs_arr_sort_stage`]) into `arr`, which may have changed
/// shape while user code ran. Each step re-reads `arr`'s length,
/// storage and flags. Index `j` takes `list[j]`; the value it held goes
/// into the list and is released with it. Past the current length the
/// array grows one index at a time. The first `Set` that fails (a
/// frozen array; a sealed, non-extensible or fixed-length one past its
/// length) records a TypeError and stops; the writes before it stay.
/// Then the indexes `[itemCount, entry_len)` still present are deleted
/// (a sealed array refuses with a TypeError). The list is released on
/// every path.
///
/// # Safety
/// `arr` is a live `Tag::Arr` cell, `list` an owned cell from
/// [`__torajs_arr_sort_stage`] over it; `entry_len` is the length the
/// sort read on entry.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_sort_write_back(arr: *mut u8, list: *mut u8, entry_len: i64) {
    unsafe {
        let done =
            write_items(arr, list).and_then(|()| delete_tail(arr, len_of(list), entry_len as u64));
        if let Err(msg) = done {
            __torajs_throw_type_error(msg.as_ptr());
        }
        __torajs_value_drop_heap(list.cast());
    }
}

/// The TypeError message of a refused `Set` / `DeletePropertyOrThrow`.
type Refused = &'static core::ffi::CStr;

const READONLY: Refused = c"Attempted to assign to readonly property.";

/// `Set(arr, j, list[j], true)` for `j` in order, stopping at the first
/// that fails.
unsafe fn write_items(arr: *mut u8, list: *mut u8) -> Result<(), Refused> {
    unsafe {
        let n = len_of(list);
        for j in 0..n {
            let cur = len_of(arr);
            let flags = flags_of(arr);
            if j < cur {
                if flags & FLAG_FROZEN != 0 {
                    return Err(READONLY);
                }
                let at = slot(arr, j);
                // a hole is a property the Set would add
                if flags & (FLAG_SEALED | FLAG_NON_EXTENSIBLE) != 0 && is_hole(arr, flags, j) {
                    return Err(READONLY);
                }
                let from = slot(list, j);
                core::ptr::swap(at, from);
                if flags & FLAG_ARR_EXOTIC_INDEX != 0 && flags & FLAG_ARR_ANY == 0 {
                    crate::define_hole::revive_index_if_hole(arr.cast(), j);
                }
                continue;
            }
            if flags & (FLAG_FROZEN | FLAG_SEALED | FLAG_NON_EXTENSIBLE | FLAG_ARR_LENGTH_RO) != 0 {
                return Err(READONLY);
            }
            crate::grow::__torajs_arr_reserve(arr, n as i64);
            let from = slot(list, j);
            *slot(arr, j) = *from;
            // the reference moved into the array; the list's copy of it
            // must not be released again
            *from = 0;
            *(arr.add(ARR_LEN_OFF) as *mut u64) = j + 1;
        }
        Ok(())
    }
}

/// Whether index `j < len` of `arr` is absent.
unsafe fn is_hole(arr: *mut u8, flags: u16, j: u64) -> bool {
    unsafe {
        if flags & FLAG_ARR_ANY != 0 {
            return flags & FLAG_ARR_ANY_HOLEY != 0 && *slot(arr, j) == 0;
        }
        flags & FLAG_ARR_EXOTIC_INDEX != 0
            && crate::define_hole::__torajs_arr_has_index(arr.cast(), j as i64) == 0
    }
}

/// `DeletePropertyOrThrow` over the present indexes of
/// `[item_count, entry_len)` — only a receiver whose holes were
/// skipped has any.
unsafe fn delete_tail(arr: *mut u8, item_count: u64, entry_len: u64) -> Result<(), Refused> {
    unsafe {
        let end = entry_len.min(len_of(arr));
        for k in item_count..end {
            let flags = flags_of(arr);
            if flags & FLAG_ARR_EXOTIC_INDEX != 0
                && crate::define_hole::__torajs_arr_has_index(arr.cast(), k as i64) == 0
            {
                continue;
            }
            let at = slot(arr, k);
            if flags & FLAG_ARR_ANY != 0 && *at == 0 {
                continue;
            }
            if flags & (FLAG_FROZEN | FLAG_SEALED) != 0 {
                return Err(c"Unable to delete property.");
            }
            if flags & FLAG_ARR_ANY != 0 {
                __torajs_value_drop_heap(*at as *mut c_void);
                *at = 0;
                crate::exotic_seam::__torajs_arr_flag_any_holey(arr.cast());
                continue;
            }
            // a typed hole: the element released, the slot holding the
            // kind's hole word, the index marked absent
            if !crate::heap_slot::clear_heap_slot(arr.cast(), k) {
                let kind = (*(arr as *const HeapHeader)).arr_elem_kind();
                *at = crate::grow_store::typed_hole_raw(kind);
            }
            crate::define_hole::mark_hole_range(arr.cast(), k, k + 1);
        }
        Ok(())
    }
}

/// `xs.sort(cmp?)` on a receiver that arrived through `any`: the entry
/// checks of [`crate::sort::__torajs_arr_any_sort`], then the same sort
/// over the list and the write-back. Answers `arr` for chaining.
///
/// # Safety
/// [`crate::sort::__torajs_arr_any_sort`]'s contract.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_any_sort_listed(
    arr: *mut u8,
    cb_env: *mut c_void,
    cb_entry: u64,
    has_cb: i64,
) -> *mut u8 {
    unsafe {
        if crate::sparse_gate::sparse_tail_rejects(
            arr as *const c_void,
            c"sparse array tail is not yet supported in Array.prototype.sort"
                .as_ptr()
                .cast(),
        ) {
            return arr;
        }
        let len = len_of(arr);
        if len < 2 || crate::define_length::__torajs_arr_frozen_guard(arr as *const c_void) != 0 {
            return arr;
        }
        let list = __torajs_arr_sort_stage(arr);
        if list.is_null() {
            return arr;
        }
        crate::sort::__torajs_arr_any_sort(list, cb_env, cb_entry, has_cb);
        if __torajs_throw_check() != 0 {
            __torajs_value_drop_heap(list.cast());
            return arr;
        }
        __torajs_arr_sort_write_back(arr, list, len as i64);
        arr
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transform::arr_alloc_with;

    /// A scalar (`ARR_KIND_I64`) cell of `cap` slots holding `vals` at
    /// logical index 0 after `head` leading slots.
    fn cell(vals: &[u64], head: u32, cap: u64) -> *mut u8 {
        unsafe {
            let p = arr_alloc_with(vals.len() as u64, cap);
            let kind = torajs_rc::ARR_KIND_I64 << torajs_rc::ARR_ELEM_KIND_SHIFT;
            *(p.add(6) as *mut u16) = kind;
            *(p.add(ARR_HEAD_OFF) as *mut u32) = head;
            for (i, &v) in vals.iter().enumerate() {
                *slot(p, i as u64) = v;
            }
            p
        }
    }

    fn read(p: *mut u8) -> Vec<u64> {
        unsafe { (0..len_of(p)).map(|i| *slot(p, i)).collect() }
    }

    fn set_flags(p: *mut u8, f: u16) {
        unsafe { *(p.add(6) as *mut u16) |= f };
    }

    #[test]
    fn same_length_swaps_the_sorted_values_in() {
        let arr = cell(&[5, 3, 8], 0, 3);
        let list = cell(&[3, 5, 8], 0, 3);
        unsafe { write_items(arr, list).unwrap() };
        assert_eq!(read(arr), [3, 5, 8]);
        // the values the array held go to the list, released with it
        assert_eq!(read(list), [5, 3, 8]);
    }

    #[test]
    fn a_shortened_array_grows_back_one_index_at_a_time() {
        let arr = cell(&[9], 0, 1);
        let list = cell(&[1, 2, 3], 0, 3);
        unsafe { write_items(arr, list).unwrap() };
        assert_eq!(read(arr), [1, 2, 3]);
        // moved references are cleared so the list does not release them
        assert_eq!(read(list), [9, 0, 0]);
    }

    #[test]
    fn a_lengthened_array_keeps_its_tail() {
        let arr = cell(&[9, 9, 9, 7, 7], 0, 5);
        let list = cell(&[1, 2, 3], 0, 3);
        unsafe { write_items(arr, list).unwrap() };
        assert_eq!(read(arr), [1, 2, 3, 7, 7]);
    }

    #[test]
    fn the_head_is_read_at_write_time() {
        let arr = cell(&[4, 6, 5], 2, 5);
        let list = cell(&[4, 5, 6], 0, 3);
        unsafe { write_items(arr, list).unwrap() };
        assert_eq!(read(arr), [4, 5, 6]);
    }

    #[test]
    fn a_frozen_array_refuses_the_first_set() {
        let arr = cell(&[5, 3], 0, 2);
        set_flags(arr, FLAG_FROZEN);
        let list = cell(&[3, 5], 0, 2);
        assert_eq!(unsafe { write_items(arr, list) }, Err(READONLY));
        assert_eq!(read(arr), [5, 3]);
    }

    #[test]
    fn a_sealed_shortened_array_refuses_past_its_length() {
        let arr = cell(&[9], 0, 1);
        set_flags(arr, FLAG_SEALED);
        let list = cell(&[1, 2, 3], 0, 3);
        assert_eq!(unsafe { write_items(arr, list) }, Err(READONLY));
        // the Set before the failing one stays
        assert_eq!(read(arr), [1]);
    }

    #[test]
    fn a_fixed_length_array_refuses_past_its_length() {
        let arr = cell(&[9, 9], 0, 2);
        set_flags(arr, FLAG_ARR_LENGTH_RO);
        let list = cell(&[1, 2, 3], 0, 3);
        assert_eq!(unsafe { write_items(arr, list) }, Err(READONLY));
        assert_eq!(read(arr), [1, 2]);
    }

    #[test]
    fn the_tail_delete_refuses_on_a_frozen_array() {
        let arr = cell(&[1, 2, 3], 0, 3);
        set_flags(arr, FLAG_FROZEN);
        assert_eq!(
            unsafe { delete_tail(arr, 1, 3) },
            Err(c"Unable to delete property.")
        );
        // nothing past the current length is deleted
        assert_eq!(unsafe { delete_tail(arr, 3, 9) }, Ok(()));
    }
}
