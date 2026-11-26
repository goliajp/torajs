//! §7.3.18 CreateListFromArrayLike for `Reflect.construct`.
//!
//! The list walk is the cold-path copy of
//! [`crate::method_call_closure_apply_like::apply_list`]'s two lanes
//! (dense Arr / array-like [[Get]]) collecting into a Vec — the
//! apply kernel's stack-buffer hot shape stays untouched.

use core::ffi::c_void;

use torajs_rc::Tag;

use crate::iter_any_result::iter_result_get;
use crate::nanbox::{AnyValue, as_void_ptr, is_cell};
use crate::nanbox_ffi::__torajs_anyv_rc_dec;

unsafe extern "C" {
    fn __torajs_throw_check() -> i64;
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
    /// torajs-arr — kind-aware boxed element read (owned +1).
    fn __torajs_arr_index_get(arr: *const c_void, idx: i64) -> u64;
}

/// Arr cell length slot — mirror of torajs-arr `layout::ARR_LEN_OFF`.
const ARR_LEN_OFF: usize = torajs_abi::arr::ARR_LEN_OFF;

/// §7.3.18 CreateListFromArrayLike → owned boxed elements. `None`
/// means a TypeError / abrupt [[Get]] is already recorded pending
/// (collected elements released).
pub(super) unsafe fn collect_list(list: AnyValue) -> Option<Vec<u64>> {
    unsafe {
        let ptr = if is_cell(list) {
            as_void_ptr(list)
        } else {
            core::ptr::null_mut()
        };
        let tag = if ptr.is_null() {
            0
        } else {
            (ptr.cast::<u8>().add(4) as *const u16).read()
        };
        if ptr.is_null()
            || tag == Tag::Str as u16
            || tag == Tag::Symbol as u16
            || tag == Tag::BigInt as u16
        {
            // §7.3.18 step 2 — a primitive argumentsList (heap-celled
            // primitives included) is a TypeError.
            __torajs_throw_type_error(
                c"Reflect.construct requires the second argument be an object".as_ptr(),
            );
            return None;
        }
        if tag == Tag::Arr as u16 {
            let n = *(ptr.cast::<u8>().add(ARR_LEN_OFF) as *const u64) as usize;
            return Some(
                (0..n)
                    .map(|i| __torajs_arr_index_get(ptr, i as i64))
                    .collect(),
            );
        }
        // Array-like: ToLength(Get(obj, "length")), then per-index
        // Get — accessor-aware, abrupt completions forward.
        let len_v = iter_result_get(list, ptr, b"length")?;
        let (t, p) = (
            crate::__torajs_anyv_unbox_tag(len_v),
            crate::__torajs_anyv_unbox_value(len_v),
        );
        let n_f = crate::coerce::any_to_number(t, p);
        // any_to_number only borrows and anyv_rc_dec no-ops on the
        // ShortStr immediate — release the materialized rc=1 Str
        // (546-02 M1 family).
        if crate::nanbox::is_short_str(len_v) && p != 0 {
            crate::__torajs_value_drop_heap(p as *mut c_void);
        }
        __torajs_anyv_rc_dec(len_v);
        if __torajs_throw_check() != 0 {
            return None;
        }
        let n = if n_f.is_nan() || n_f <= 0.0 {
            0
        } else {
            n_f.trunc().min(9007199254740991.0) as usize
        };
        let mut boxed: Vec<u64> = Vec::with_capacity(n);
        for i in 0..n {
            let key = i.to_string();
            let Some(v) = iter_result_get(list, ptr, key.as_bytes()) else {
                for b in &boxed {
                    __torajs_anyv_rc_dec(*b);
                }
                return None;
            };
            boxed.push(v);
        }
        Some(boxed)
    }
}
