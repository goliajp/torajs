//! `Iterator.zipKeyed(obj, options)` — RFC 20260730-iterator-global
//! 刀 5c (proposal-joint-iteration, stage 3).
//!
//! The keyed sibling of zip: the columns come from `obj`'s own
//! enumerable properties, string and symbol keyed, in
//! [[OwnPropertyKeys]] order — each key's descriptor is read when the
//! walk reaches it, and a key whose value is undefined is left out.
//! Each value opens through GetIteratorFlattenable with
//! REJECT-STRINGS, longest-mode padding reads `Get(paddingOption,
//! key)` per key instead of iterating, and every row materializes as
//! a fresh null-prototype object carrying the same keys.
//!
//! The minted cell is the SAME kind-ZIP_KEYED IterHelper shape zip
//! uses — the keys snapshot (an owned `Array` of key cells, elem-kind
//! marked HEAP so the drop glue releases them) parks in the
//! otherwise-unused inner slot, and the shared row step serves both
//! kinds through `RowSink`.

use core::ffi::c_void;

use crate::iter_from::derive_flattenable;
use crate::iter_helper::{
    COUNTER_OFF, FN_OFF, INNER_OFF, ITER_HELPER_ZIP_KEYED, iter_helper_cell_alloc,
};
use crate::iter_zip_shared::{
    ARR_DATA_PTR_OFF, ARR_LEN_OFF, Columns, ZIP_MODE_LONGEST, av_is_object, zip_parse_options,
};
use crate::nanbox::{AnyValue, VALUE_UNDEFINED};
use crate::nanbox_ffi::__torajs_anyv_rc_dec;

unsafe extern "C" {
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
    fn __torajs_throw_check() -> i64;
    fn __torajs_arr_alloc_any(cap: u64) -> *mut u8;
    fn __torajs_arr_push_any(arr: *mut c_void, tag: u64, value: u64) -> *mut u8;
    fn __torajs_arr_drop_any(arr: *mut c_void);
    fn __torajs_arr_alloc(cap: u64) -> *mut u8;
    fn __torajs_arr_push(arr: *mut u8, value: i64) -> *mut u8;
    fn __torajs_rc_inc(p: *mut c_void);
    /// torajs-meta — every own key, strings then symbols, as a +1-rc
    /// array of key cells (§10.1.11.1 order); NULL on a pending throw.
    fn __torajs_anyv_own_keys_all(obj_any: u64) -> *mut c_void;
    /// torajs-arr — stamp the keys array's elem kind (HEAP) so its
    /// drop releases the key cells.
    fn __torajs_arr_mark_kind(arr: *mut c_void, chain: u64);
    fn __torajs_arr_drop_heap(arr: *mut c_void);
}

/// `ARR_KIND_HEAP` chain level (mirror of `torajs_rc`).
const KIND_CHAIN_HEAP: u64 = torajs_abi::ARR_KIND_HEAP as u64;

/// `Iterator.zipKeyed(obj, options)` kernel. Undefined with a
/// pending throw on any refusal (open columns close per
/// IfAbruptCloseIterators).
///
/// # Safety
/// `obj` / `options` carry valid AnyValue bit patterns (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_iterator_zip_keyed(obj: AnyValue, options: AnyValue) -> AnyValue {
    unsafe {
        // Step 1 — obj must be an Object.
        if !av_is_object(obj) {
            __torajs_throw_type_error(c"Iterator.zipKeyed argument is not an object".as_ptr());
            return VALUE_UNDEFINED;
        }
        // Steps 2-6 — options / mode / padding option (shared).
        let Some((mode, padding_opt)) = zip_parse_options(options) else {
            return VALUE_UNDEFINED;
        };
        // Steps 7-8 — walk [[OwnPropertyKeys]], keeping the enumerable
        // keys whose value is not undefined, and open one column each.
        let all = __torajs_anyv_own_keys_all(obj);
        if all.is_null() {
            return VALUE_UNDEFINED;
        }
        __torajs_arr_mark_kind(all, KIND_CHAIN_HEAP);
        let mut keys = __torajs_arr_alloc(0) as *mut c_void;
        __torajs_arr_mark_kind(keys, KIND_CHAIN_HEAP);
        let mut cols = Columns::new();
        let opened = open_columns(obj, all, &mut keys, &mut cols);
        __torajs_arr_drop_heap(all);
        let count = cols.len();
        if !opened {
            cols.close_and_drop();
            __torajs_arr_drop_heap(keys);
            return VALUE_UNDEFINED;
        }
        let key_data = ((keys as *const u8).add(ARR_DATA_PTR_OFF) as *const *const u8).read();
        // Step 9 — longest-mode padding: Get(paddingOption, key) per
        // key (an absent key pads undefined; no iteration).
        let mut padding_arr: *mut c_void = core::ptr::null_mut();
        if mode == ZIP_MODE_LONGEST {
            padding_arr = __torajs_arr_alloc_any(count) as *mut c_void;
            for i in 0..count {
                let v = if padding_opt != VALUE_UNDEFINED {
                    let key = (key_data.add(i as usize * 8) as *const *mut c_void).read();
                    let v = crate::index_any_keyed::__torajs_any_index_get_keyed(
                        padding_opt,
                        crate::nanbox_encode::__torajs_anyv_box_pointer(key),
                    );
                    if __torajs_throw_check() != 0 {
                        __torajs_anyv_rc_dec(v);
                        cols.close_and_drop();
                        __torajs_arr_drop_any(padding_arr);
                        __torajs_arr_drop_heap(keys);
                        return VALUE_UNDEFINED;
                    }
                    v
                } else {
                    VALUE_UNDEFINED
                };
                // The owned value transfers into the slot.
                let (t, p) = (
                    crate::__torajs_anyv_unbox_tag(v),
                    crate::__torajs_anyv_unbox_value(v),
                );
                padding_arr = __torajs_arr_push_any(padding_arr, t as u64, p as u64) as *mut c_void;
            }
        }
        // Step 10 — mint; the keys snapshot transfers to inner.
        crate::iter_zip::publish_zip_entries();
        let cell = iter_helper_cell_alloc(ITER_HELPER_ZIP_KEYED);
        cols.park(cell);
        if !padding_arr.is_null() {
            *(cell.add(FN_OFF) as *mut u64) =
                crate::nanbox_encode::__torajs_anyv_box_pointer(padding_arr);
        }
        *(cell.add(COUNTER_OFF) as *mut u64) = mode;
        *(cell.add(INNER_OFF) as *mut u64) = crate::nanbox_encode::__torajs_anyv_box_pointer(keys);
        crate::nanbox_encode::__torajs_anyv_box_pointer(cell as *mut c_void)
    }
}

/// Steps 7-8's walk over `all`: per key, [[GetOwnProperty]] (only an
/// enumerable one counts), then Get, then — for a value that is not
/// undefined — record the key and open its column. False with a
/// pending throw; whatever opened so far stays in `cols` for the
/// caller's close.
unsafe fn open_columns(
    obj: AnyValue,
    all: *mut c_void,
    keys: &mut *mut c_void,
    cols: &mut Columns,
) -> bool {
    unsafe {
        let n = (all.cast::<u8>().add(ARR_LEN_OFF) as *const u64).read();
        let data = ((all as *const u8).add(ARR_DATA_PTR_OFF) as *const *const *mut c_void).read();
        for i in 0..n {
            let key = data.add(i as usize).read();
            let enumerable = crate::prop_enumerable::__torajs_any_prop_enumerable(obj, key);
            if __torajs_throw_check() != 0 {
                return false;
            }
            if enumerable == 0 {
                continue;
            }
            let value = crate::index_any_keyed::__torajs_any_index_get_keyed(
                obj,
                crate::nanbox_encode::__torajs_anyv_box_pointer(key),
            );
            if __torajs_throw_check() != 0 {
                __torajs_anyv_rc_dec(value);
                return false;
            }
            if value == VALUE_UNDEFINED {
                continue;
            }
            __torajs_rc_inc(key);
            *keys = __torajs_arr_push(*keys as *mut u8, key as i64) as *mut c_void;
            let it = derive_flattenable(value, false);
            __torajs_anyv_rc_dec(value);
            if !it.is_some_and(|it| cols.admit(it)) {
                return false;
            }
        }
        true
    }
}
