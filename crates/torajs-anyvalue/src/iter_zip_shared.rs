//! Shared substrate for `Iterator.zip` / `Iterator.zipKeyed` — RFC
//! 20260730-iterator-global 刀 5b/5c (proposal-joint-iteration).
//!
//! Both statics parse the same options bag (mode / longest-mode
//! padding), keep their open columns in an `Array<Any>` whose
//! exhausted slots overwrite to undefined, and drive the same
//! three-mode row step — they differ only in how a row materializes
//! (array vs key-tagged object), which [`RowSink`] abstracts.

use core::ffi::c_void;

use crate::iter_helper::{NEXT_OFF, UNDERLYING_OFF};
use crate::nanbox::{AnyValue, VALUE_UNDEFINED, as_void_ptr, is_cell, is_short_str};
use torajs_rc::Tag;

unsafe extern "C" {
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
    fn __torajs_throw_check() -> i64;
    fn __torajs_arr_alloc_any(cap: u64) -> *mut u8;
    fn __torajs_arr_push_any(arr: *mut c_void, tag: u64, value: u64) -> *mut u8;
    fn __torajs_arr_get_any_boxed(arr: *const c_void, i: u64) -> u64;
    fn __torajs_arr_drop_any(arr: *mut c_void);
    fn __torajs_str_alloc(bytes: *const u8, len: i64) -> *mut u8;
    fn __torajs_str_drop(s: *mut c_void);
    fn __torajs_dynobj_set(dst: *mut *mut c_void, key: *mut c_void, tag: u64, value: u64);
    fn __torajs_value_drop_heap(p: *mut c_void);
}

/// Array length word (mirror of `torajs-arr::layout::ARR_LEN_OFF`).
pub(crate) const ARR_LEN_OFF: usize = torajs_abi::arr::ARR_LEN_OFF;
/// B1 data pointer slot (mirror of `layout::ARR_DATA_PTR_OFF`).
pub(crate) const ARR_DATA_PTR_OFF: usize = torajs_abi::arr::ARR_DATA_PTR_OFF;
/// torajs-str Str layout — u64 length at +8, payload at +16.
const STR_LEN_OFF: usize = torajs_abi::str::STR_LEN_OFF;
const STR_HDR_SIZE: usize = torajs_abi::str::STR_HDR_SIZE;

/// Member-protocol slot tags.
pub(crate) const TAG_UNDEF: u64 = torajs_abi::AnySlotTag::Undef as u64;
pub(crate) const TAG_HEAP: u64 = torajs_abi::AnySlotTag::Heap as u64;

/// Modes (the cell's counter word).
pub(crate) const ZIP_MODE_SHORTEST: u64 = 0;
pub(crate) const ZIP_MODE_LONGEST: u64 = 1;
pub(crate) const ZIP_MODE_STRICT: u64 = 2;

/// True when `v` is a language-value Object (a heap cell that is not
/// a primitive Str / Symbol / BigInt cell).
/// # Safety
/// `v` is a live AnyValue.
pub unsafe fn av_is_object(v: AnyValue) -> bool {
    if is_short_str(v) || !is_cell(v) {
        return false;
    }
    let t = unsafe { (as_void_ptr(v).cast::<u8>().add(4) as *const u16).read() };
    t != Tag::Str as u16 && t != Tag::Symbol as u16 && t != Tag::BigInt as u16
}

/// Compare a string-family AnyValue against ASCII `expect`. Only
/// called after the string-family gate; materializes through
/// ToString (no coercion side effects on an actual string).
unsafe fn str_av_eq(v: AnyValue, expect: &[u8]) -> bool {
    unsafe {
        let s = crate::nanbox_ffi::__torajs_anyv_to_str(v);
        if s.is_null() {
            return false;
        }
        let len = (s.cast::<u8>().add(STR_LEN_OFF) as *const u32).read() as usize;
        let eq = len == expect.len()
            && core::slice::from_raw_parts(s.cast::<u8>().add(STR_HDR_SIZE), len) == expect;
        __torajs_str_drop(s);
        eq
    }
}

/// True when `v` sits in the string family (ShortStr immediate or a
/// Str-tagged cell — Substr views share the tag).
unsafe fn av_is_string(v: AnyValue) -> bool {
    if is_short_str(v) {
        return true;
    }
    is_cell(v)
        && unsafe { (as_void_ptr(v).cast::<u8>().add(4) as *const u16).read() } == Tag::Str as u16
}

/// Borrowed member read `(tag, payload)` off an object, string key.
pub(crate) unsafe fn member_pair(obj: AnyValue, name: &[u8]) -> (u64, u64) {
    unsafe {
        let key = __torajs_str_alloc(name.as_ptr(), name.len() as i64);
        let pair = member_pair_cell(obj, key as *const c_void);
        __torajs_str_drop(key as *mut c_void);
        pair
    }
}

/// Borrowed member read with an existing key cell.
/// # Safety
/// `obj` is a live AnyValue; `key` a live Str cell.
#[inline]
pub unsafe fn member_pair_cell(obj: AnyValue, key: *const c_void) -> (u64, u64) {
    unsafe {
        let tag = crate::member_get::__torajs_any_member_get_tag(obj, key);
        let payload = if tag == TAG_UNDEF {
            0
        } else {
            crate::member_get_value::__torajs_any_member_get_value(obj, key)
        };
        (tag, payload)
    }
}

/// GetOptionsObject + mode + (longest) padding-option — the shared
/// head of both statics. `None` = pending throw.
pub(crate) unsafe fn zip_parse_options(options: AnyValue) -> Option<(u64, AnyValue)> {
    unsafe {
        if options != VALUE_UNDEFINED && !av_is_object(options) {
            __torajs_throw_type_error(c"Iterator.zip options is not an object".as_ptr());
            return None;
        }
        let mut mode = ZIP_MODE_SHORTEST;
        if options != VALUE_UNDEFINED {
            let (t, p) = member_pair(options, b"mode");
            if t != TAG_UNDEF {
                let mode_av = crate::nanbox_encode::__torajs_anyv_box_from_pair(t as i64, p as i64);
                if !av_is_string(mode_av) {
                    __torajs_throw_type_error(c"Iterator.zip mode is invalid".as_ptr());
                    return None;
                }
                mode = if str_av_eq(mode_av, b"shortest") {
                    ZIP_MODE_SHORTEST
                } else if str_av_eq(mode_av, b"longest") {
                    ZIP_MODE_LONGEST
                } else if str_av_eq(mode_av, b"strict") {
                    ZIP_MODE_STRICT
                } else {
                    __torajs_throw_type_error(c"Iterator.zip mode is invalid".as_ptr());
                    return None;
                };
            }
        }
        let mut padding_opt = VALUE_UNDEFINED;
        if mode == ZIP_MODE_LONGEST && options != VALUE_UNDEFINED {
            let (t, p) = member_pair(options, b"padding");
            if t != TAG_UNDEF {
                let pad_av = crate::nanbox_encode::__torajs_anyv_box_from_pair(t as i64, p as i64);
                if !av_is_object(pad_av) {
                    __torajs_throw_type_error(c"Iterator.zip padding is not an object".as_ptr());
                    return None;
                }
                padding_opt = pad_av;
            }
        }
        Some((mode, padding_opt))
    }
}

/// IteratorCloseAll over every still-open iterator in `iters`: last
/// to first, each close carrying the completion so far — a pending
/// throw stays the result and whatever a later close raises is
/// dropped; otherwise the first close that throws becomes it. Slots
/// keep their references — the cell drop glue (or the caller's
/// explicit drop) releases them.
pub(crate) unsafe fn close_open_iters(iters: *const c_void, count: u64) {
    unsafe {
        for j in (0..count).rev() {
            let av = __torajs_arr_get_any_boxed(iters, j);
            if av != VALUE_UNDEFINED {
                close_carrying(av);
            }
        }
    }
}

/// IteratorClose(iter, completion) where the completion is a throw
/// exactly when one is pending.
pub(crate) unsafe fn close_carrying(iter: AnyValue) {
    unsafe {
        if __torajs_throw_check() != 0 {
            crate::iter_any_close::iter_close_under_pending_throw(iter);
        } else {
            crate::iter_any_close::__torajs_iter_close_value(iter);
        }
    }
}

/// One row under construction — an `Array<Any>` for zip, a fresh
/// dynobj keyed off the mint-time keys snapshot for zipKeyed. `put`
/// takes the `(tag, value)` pair OWNED (push / set transfer, exactly
/// one consumer per pair).
pub(crate) enum RowSink {
    Arr(*mut c_void),
    /// `(row dynobj, keys Arr<Str> cell)` — the key for column `i`
    /// reads from the typed keys array's data slots.
    Obj(*mut c_void, *const c_void),
}

impl RowSink {
    pub(crate) unsafe fn put_column(&mut self, i: u64, tag: u64, value: u64) {
        unsafe {
            match self {
                RowSink::Arr(arr) => {
                    *arr = __torajs_arr_push_any(*arr, tag, value) as *mut c_void;
                }
                RowSink::Obj(obj, keys) => {
                    let data =
                        ((*keys as *const u8).add(ARR_DATA_PTR_OFF) as *const *const u8).read();
                    let key = (data.add(i as usize * 8) as *const *mut c_void).read();
                    if crate::member_get_symbol::key_is_symbol(key) {
                        // symbol keys live outside the string entries;
                        // the member write may relocate the object
                        let mut slot = *obj as u64;
                        crate::member_set::any_member_set_impl(
                            &mut slot, key, tag, value, -1, true,
                        );
                        *obj = slot as *mut c_void;
                    } else {
                        __torajs_dynobj_set(obj, key, tag, value);
                    }
                }
            }
        }
    }

    /// The finished row as an owned AnyValue.
    pub(crate) unsafe fn finish(self) -> AnyValue {
        unsafe {
            match self {
                RowSink::Arr(arr) => crate::nanbox_encode::__torajs_anyv_box_pointer(arr),
                RowSink::Obj(obj, _) => obj as u64,
            }
        }
    }

    /// Abandon a half-built row (done / abrupt exits).
    pub(crate) unsafe fn abandon(self) {
        unsafe {
            match self {
                RowSink::Arr(arr) => __torajs_arr_drop_any(arr),
                RowSink::Obj(obj, _) => __torajs_value_drop_heap(obj),
            }
        }
    }
}

/// Close every still-open column — the return() face and any other
/// early finish.
///
/// # Safety
/// `ptr` is a live IterHelper cell of kind ZIP / ZIP_KEYED.
pub(crate) unsafe fn iter_zip_close_all(ptr: *mut c_void) {
    unsafe {
        let p = ptr.cast::<u8>();
        let iters_av = (p.add(UNDERLYING_OFF) as *const u64).read();
        let iters = as_void_ptr(iters_av) as *const c_void;
        let count = (iters.cast::<u8>().add(ARR_LEN_OFF) as *const u64).read();
        close_open_iters(iters, count);
    }
}

/// The input iterators a static has opened so far, each beside the
/// `next` method its GetIteratorDirect read (undefined when the
/// legacy step driver keeps the iterator).
pub(crate) struct Columns {
    pub(crate) iters: *mut c_void,
    nexts: *mut c_void,
}

impl Columns {
    pub(crate) unsafe fn new() -> Self {
        unsafe {
            Columns {
                iters: __torajs_arr_alloc_any(0) as *mut c_void,
                nexts: __torajs_arr_alloc_any(0) as *mut c_void,
            }
        }
    }

    pub(crate) unsafe fn len(&self) -> u64 {
        unsafe { (self.iters.cast::<u8>().add(ARR_LEN_OFF) as *const u64).read() }
    }

    /// Append the owned iterator `it` once its `next` is read. False
    /// with a pending throw when that Get threw — `it` is released
    /// without a close, as it never joined the list.
    pub(crate) unsafe fn admit(&mut self, it: AnyValue) -> bool {
        unsafe {
            let Ok(next) = crate::iter_helper_next::resolve_next_method(it) else {
                crate::nanbox_ffi::__torajs_anyv_rc_dec(it);
                return false;
            };
            self.iters = __torajs_arr_push_any(self.iters, TAG_HEAP, it) as *mut c_void;
            let (t, p) = (
                crate::__torajs_anyv_unbox_tag(next),
                crate::__torajs_anyv_unbox_value(next),
            );
            self.nexts = __torajs_arr_push_any(self.nexts, t as u64, p as u64) as *mut c_void;
            true
        }
    }

    pub(crate) unsafe fn drop_lists(self) {
        unsafe {
            __torajs_arr_drop_any(self.iters);
            __torajs_arr_drop_any(self.nexts);
        }
    }

    /// IteratorCloseAll over the list, then release it.
    pub(crate) unsafe fn close_and_drop(self) {
        unsafe {
            close_open_iters(self.iters, self.len());
            self.drop_lists();
        }
    }

    /// Hand both lists to a freshly minted cell.
    pub(crate) unsafe fn park(self, cell: *mut u8) {
        unsafe {
            *(cell.add(UNDERLYING_OFF) as *mut u64) =
                crate::nanbox_encode::__torajs_anyv_box_pointer(self.iters);
            *(cell.add(NEXT_OFF) as *mut u64) =
                crate::nanbox_encode::__torajs_anyv_box_pointer(self.nexts);
        }
    }
}
