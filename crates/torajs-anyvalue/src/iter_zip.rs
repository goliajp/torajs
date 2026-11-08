//! `Iterator.zip(iterables, options)` — RFC 20260730-iterator-global
//! 刀 5b (proposal-joint-iteration, stage 3).
//!
//! The static opens EVERY input iterator eagerly (GetIteratorFlattenable
//! with REJECT-STRINGS over each element of `iterables`; an abrupt
//! open closes everything already open) and answers a lazy kind-ZIP
//! IterHelper cell:
//!
//! - underlying = the open iterators `Array<Any>` — an exhausted
//!   slot is overwritten with undefined (`arr_set_any` drops the
//!   cell) so "still open" is exactly "slot is not undefined";
//! - fn        = the padding `Array<Any>` (longest mode; undefined
//!   otherwise);
//! - counter   = the mode (0 shortest / 1 longest / 2 strict);
//! - inner     = unused for zip (zipKeyed parks its keys snapshot
//!   here — the row step below serves both kinds through
//!   [`RowSink`]).
//!
//! Each step drives every open iterator once, per the proposal's
//! IteratorZip closure: shortest finishes (closing the others) on the
//! first done; longest substitutes `padding[i]` and finishes when no
//! iterator remains open (abandoning the row when the LAST column
//! retires); strict requires column 0 to finish first and every
//! sibling to agree. Options parsing / column bookkeeping shared with
//! zipKeyed in [`crate::iter_zip_shared`].

use core::ffi::c_void;

use crate::iter_from::{derive_flattenable, get_iterator_sync};
use crate::iter_helper::{
    ALIVE_OFF, COUNTER_OFF, FN_OFF, INNER_OFF, ITER_HELPER_ZIP, ITER_HELPER_ZIP_KEYED, KIND_OFF,
    NEXT_OFF, UNDERLYING_OFF, iter_helper_cell_alloc,
};
use crate::iter_helper_next::{resolve_next_method, step_via};
use crate::iter_zip_shared::{
    ARR_LEN_OFF, Columns, RowSink, TAG_UNDEF, ZIP_MODE_LONGEST, ZIP_MODE_SHORTEST, ZIP_MODE_STRICT,
    av_is_object, close_carrying, close_open_iters, iter_zip_close_all, zip_parse_options,
};
use crate::nanbox::{AnyValue, VALUE_UNDEFINED, as_void_ptr};
use crate::nanbox_ffi::__torajs_anyv_rc_dec;

unsafe extern "C" {
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
    fn __torajs_throw_check() -> i64;
    fn __torajs_arr_alloc_any(cap: u64) -> *mut u8;
    fn __torajs_arr_push_any(arr: *mut c_void, tag: u64, value: u64) -> *mut u8;
    fn __torajs_arr_get_any_boxed(arr: *const c_void, i: u64) -> u64;
    /// In-bounds slot overwrite — drops the previous heap value and
    /// takes the new pair WITHOUT inc (transfer).
    fn __torajs_arr_set_any(arr: *mut c_void, i: u64, tag: u64, value: u64);
    fn __torajs_arr_drop_any(arr: *mut c_void);
    fn __torajs_dynobj_alloc() -> *mut c_void;
    fn __torajs_dynobj_mark_null_proto(obj: *mut c_void);
}

/// `Iterator.zip(iterables, options)` kernel. Validates options,
/// opens every input iterator eagerly, collects longest-mode padding,
/// and mints the kind-ZIP cell. Undefined with a pending throw on any
/// refusal (everything already open is closed per
/// IfAbruptCloseIterators).
///
/// # Safety
/// `iterables` / `options` carry valid AnyValue bit patterns
/// (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_iterator_zip(iterables: AnyValue, options: AnyValue) -> AnyValue {
    unsafe {
        // Step 1 — iterables must be an Object.
        if !av_is_object(iterables) {
            __torajs_throw_type_error(c"Iterator.zip iterables is not an object".as_ptr());
            return VALUE_UNDEFINED;
        }
        // Steps 2-6 — options / mode / padding option (shared).
        let Some((mode, padding_opt)) = zip_parse_options(options) else {
            return VALUE_UNDEFINED;
        };
        // Steps 7-8 — GetIterator(iterables), then open every input
        // iterator eagerly.
        let Some(outer) = get_iterator_sync(iterables) else {
            return VALUE_UNDEFINED;
        };
        let Ok(outer_next) = resolve_next_method(outer) else {
            __torajs_anyv_rc_dec(outer);
            return VALUE_UNDEFINED;
        };
        let mut cols = Columns::new();
        loop {
            let mut item: AnyValue = VALUE_UNDEFINED;
            let hit = step_via(outer, outer_next, &mut item);
            if hit == 0 {
                if __torajs_throw_check() != 0 {
                    cols.close_and_drop();
                    __torajs_anyv_rc_dec(outer_next);
                    __torajs_anyv_rc_dec(outer);
                    return VALUE_UNDEFINED;
                }
                break;
            }
            let opened = derive_flattenable(item, false);
            __torajs_anyv_rc_dec(item);
            if !opened.is_some_and(|it| cols.admit(it)) {
                // The close list is « inputIter » ++ iters, closed
                // last to first.
                let n = cols.len();
                close_open_iters(cols.iters, n);
                close_carrying(outer);
                cols.drop_lists();
                __torajs_anyv_rc_dec(outer_next);
                __torajs_anyv_rc_dec(outer);
                return VALUE_UNDEFINED;
            }
        }
        __torajs_anyv_rc_dec(outer_next);
        __torajs_anyv_rc_dec(outer);
        let iters = cols.iters;
        let count = (iters.cast::<u8>().add(ARR_LEN_OFF) as *const u64).read();
        // Step 9 — longest-mode padding list, exactly `count` long.
        let mut padding_arr: *mut c_void = core::ptr::null_mut();
        if mode == ZIP_MODE_LONGEST {
            padding_arr = __torajs_arr_alloc_any(count) as *mut c_void;
            if padding_opt != VALUE_UNDEFINED
                && !zip_padding_from_iterable(padding_opt, count, &mut padding_arr)
            {
                cols.close_and_drop();
                __torajs_arr_drop_any(padding_arr);
                return VALUE_UNDEFINED;
            }
            let mut filled = (padding_arr.cast::<u8>().add(ARR_LEN_OFF) as *const u64).read();
            while filled < count {
                padding_arr = __torajs_arr_push_any(padding_arr, TAG_UNDEF, 0) as *mut c_void;
                filled += 1;
            }
        }
        // Step 10 — mint.
        publish_zip_entries();
        let cell = iter_helper_cell_alloc(ITER_HELPER_ZIP);
        cols.park(cell);
        if !padding_arr.is_null() {
            *(cell.add(FN_OFF) as *mut u64) =
                crate::nanbox_encode::__torajs_anyv_box_pointer(padding_arr);
        }
        *(cell.add(COUNTER_OFF) as *mut u64) = mode;
        crate::nanbox_encode::__torajs_anyv_box_pointer(cell as *mut c_void)
    }
}

/// The padding list read off `GetIterator(paddingOption)`: up to
/// `count` values, closing the padding iterator when it did not run
/// out. False with a pending throw (the caller closes the inputs).
unsafe fn zip_padding_from_iterable(pad: AnyValue, count: u64, arr: &mut *mut c_void) -> bool {
    unsafe {
        let Some(pad_iter) = get_iterator_sync(pad) else {
            return false;
        };
        let Ok(pad_next) = resolve_next_method(pad_iter) else {
            __torajs_anyv_rc_dec(pad_iter);
            return false;
        };
        let mut using = true;
        for _ in 0..count {
            let mut item: AnyValue = VALUE_UNDEFINED;
            let hit = step_via(pad_iter, pad_next, &mut item);
            if hit == 0 {
                if __torajs_throw_check() != 0 {
                    __torajs_anyv_rc_dec(pad_next);
                    __torajs_anyv_rc_dec(pad_iter);
                    return false;
                }
                using = false;
                break;
            }
            // Transfer the stepped value into the slot.
            let (t, p) = (
                crate::__torajs_anyv_unbox_tag(item),
                crate::__torajs_anyv_unbox_value(item),
            );
            *arr = __torajs_arr_push_any(*arr, t as u64, p as u64) as *mut c_void;
        }
        if using {
            crate::iter_any_close::__torajs_iter_close_value(pad_iter);
        }
        __torajs_anyv_rc_dec(pad_next);
        __torajs_anyv_rc_dec(pad_iter);
        __torajs_throw_check() == 0
    }
}

/// The step and close the helper protocol reaches a zip cell through
/// (see `iter_minted_entries`); both statics publish them as they mint.
pub(crate) fn publish_zip_entries() {
    crate::iter_minted_entries::ZIP.publish(iter_zip_step, iter_zip_close_all);
}

/// One protocol step of a kind-ZIP / kind-ZIP_KEYED cell — the
/// proposal's IteratorZip closure body, row shape per [`RowSink`].
/// 1 with `*out` owning the fresh row, 0 on done / pending throw.
///
/// # Safety
/// `ptr` is a live IterHelper cell of kind ZIP / ZIP_KEYED (alive
/// already checked by the caller); `out` is writable.
unsafe fn iter_zip_step(ptr: *mut c_void, out: *mut AnyValue) -> i64 {
    unsafe {
        let p = ptr.cast::<u8>();
        let keyed = p.add(KIND_OFF).read() == ITER_HELPER_ZIP_KEYED;
        let mode = (p.add(COUNTER_OFF) as *const u64).read();
        let iters_av = (p.add(UNDERLYING_OFF) as *const u64).read();
        let iters = as_void_ptr(iters_av);
        let count = (iters.cast::<u8>().add(ARR_LEN_OFF) as *const u64).read();
        let padding_av = (p.add(FN_OFF) as *const u64).read();
        let nexts = as_void_ptr((p.add(NEXT_OFF) as *const u64).read());
        if count == 0 {
            (p.add(ALIVE_OFF)).write(0);
            return 0;
        }
        if mode == ZIP_MODE_LONGEST {
            // Done exactly when no iterator remains open.
            let mut any_open = false;
            for i in 0..count {
                if __torajs_arr_get_any_boxed(iters, i) != VALUE_UNDEFINED {
                    any_open = true;
                    break;
                }
            }
            if !any_open {
                (p.add(ALIVE_OFF)).write(0);
                return 0;
            }
        }
        let mut sink = if keyed {
            let keys_av = (p.add(INNER_OFF) as *const u64).read();
            let row = __torajs_dynobj_alloc();
            __torajs_dynobj_mark_null_proto(row);
            RowSink::Obj(row, as_void_ptr(keys_av))
        } else {
            RowSink::Arr(__torajs_arr_alloc_any(count) as *mut c_void)
        };
        for i in 0..count {
            let iter_av = __torajs_arr_get_any_boxed(iters, i);
            if iter_av == VALUE_UNDEFINED {
                // Longest — exhausted column reads its padding.
                // AnyValue-shaped inc (546-02): the pair-shaped
                // payload_rc_inc double-staked a ShortStr's
                // materialized Str; no-op inc + the put's single
                // transfer balance the materialization.
                let pad = __torajs_arr_get_any_boxed(as_void_ptr(padding_av), i);
                crate::nanbox_ffi::__torajs_anyv_rc_inc(pad);
                let (t, v) = (
                    crate::__torajs_anyv_unbox_tag(pad),
                    crate::__torajs_anyv_unbox_value(pad),
                );
                sink.put_column(i, t as u64, v as u64);
                continue;
            }
            let mut item: AnyValue = VALUE_UNDEFINED;
            let hit = step_via(iter_av, __torajs_arr_get_any_boxed(nexts, i), &mut item);
            if hit == 1 {
                let (t, v) = (
                    crate::__torajs_anyv_unbox_tag(item),
                    crate::__torajs_anyv_unbox_value(item),
                );
                sink.put_column(i, t as u64, v as u64);
                continue;
            }
            if __torajs_throw_check() != 0 {
                // Abrupt step — the column is spent (spec removes it
                // from openIters); close the surviving columns, die.
                __torajs_arr_set_any(iters, i, TAG_UNDEF, 0);
                close_open_iters(iters, count);
                (p.add(ALIVE_OFF)).write(0);
                sink.abandon();
                return 0;
            }
            // Column i finished — remove it from the open set (the
            // slot overwrite drops the cell) so the close sweeps
            // below never call return() on a finished iterator.
            __torajs_arr_set_any(iters, i, TAG_UNDEF, 0);
            match mode {
                ZIP_MODE_SHORTEST => {
                    close_open_iters(iters, count);
                    (p.add(ALIVE_OFF)).write(0);
                    sink.abandon();
                    return 0;
                }
                ZIP_MODE_STRICT => {
                    if i != 0 {
                        __torajs_throw_type_error(
                            c"Iterator.zip strict mode: lengths differ".as_ptr(),
                        );
                        close_open_iters(iters, count);
                        (p.add(ALIVE_OFF)).write(0);
                        sink.abandon();
                        return 0;
                    }
                    // Column 0 done first — every sibling must agree.
                    for k in 1..count {
                        let sib = __torajs_arr_get_any_boxed(iters, k);
                        if sib == VALUE_UNDEFINED {
                            continue;
                        }
                        let mut sv: AnyValue = VALUE_UNDEFINED;
                        let shit = step_via(sib, __torajs_arr_get_any_boxed(nexts, k), &mut sv);
                        if shit == 1 {
                            // Sibling still has values — strict
                            // refuses; it stays open and gets closed
                            // with the rest.
                            __torajs_anyv_rc_dec(sv);
                            __torajs_throw_type_error(
                                c"Iterator.zip strict mode: lengths differ".as_ptr(),
                            );
                            close_open_iters(iters, count);
                            (p.add(ALIVE_OFF)).write(0);
                            sink.abandon();
                            return 0;
                        }
                        // Done (agrees) or abrupt — either way the
                        // column is spent.
                        __torajs_arr_set_any(iters, k, TAG_UNDEF, 0);
                        if __torajs_throw_check() != 0 {
                            close_open_iters(iters, count);
                            (p.add(ALIVE_OFF)).write(0);
                            sink.abandon();
                            return 0;
                        }
                    }
                    (p.add(ALIVE_OFF)).write(0);
                    sink.abandon();
                    return 0;
                }
                _ => {
                    // Longest — the column was already retired above.
                    // If it was the LAST open column the row is
                    // abandoned, per the proposal's "openIters is
                    // empty → return ReturnCompletion" (a trailing
                    // all-padding row would over-run the longest
                    // input).
                    let mut any_open = false;
                    for j in 0..count {
                        if __torajs_arr_get_any_boxed(iters, j) != VALUE_UNDEFINED {
                            any_open = true;
                            break;
                        }
                    }
                    if !any_open {
                        (p.add(ALIVE_OFF)).write(0);
                        sink.abandon();
                        return 0;
                    }
                    // Substitute the retired column's padding.
                    // Same AnyValue-shaped inc as the longest arm
                    // above (546-02).
                    let pad = __torajs_arr_get_any_boxed(as_void_ptr(padding_av), i);
                    crate::nanbox_ffi::__torajs_anyv_rc_inc(pad);
                    let (t, v) = (
                        crate::__torajs_anyv_unbox_tag(pad),
                        crate::__torajs_anyv_unbox_value(pad),
                    );
                    sink.put_column(i, t as u64, v as u64);
                }
            }
        }
        *out = sink.finish();
        1
    }
}
