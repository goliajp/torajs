//! The options bag of `Iterator.zip` / `Iterator.zipKeyed`
//! (proposal-joint-iteration, GetOptionsObject and the `mode` /
//! `padding` reads): each read is a `[[Get]]`, so a getter on the
//! options object runs, and its result is owned.

use crate::iter_zip_shared::{ZIP_MODE_LONGEST, ZIP_MODE_SHORTEST, ZIP_MODE_STRICT, av_is_object};
use crate::nanbox::{AnyValue, VALUE_UNDEFINED, as_void_ptr, is_cell, is_short_str};
use torajs_rc::Tag;

unsafe extern "C" {
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
    fn __torajs_throw_check() -> i64;
    fn __torajs_str_drop(s: *mut core::ffi::c_void);
}

/// torajs-str Str layout — u64 length at +8, payload at +16.
const STR_LEN_OFF: usize = torajs_abi::str::STR_LEN_OFF;
const STR_HDR_SIZE: usize = torajs_abi::str::STR_HDR_SIZE;

/// The padding option the longest mode read, owned (`undefined` when
/// absent or in another mode); released when dropped.
pub(crate) struct Padding(pub(crate) AnyValue);

impl Drop for Padding {
    fn drop(&mut self) {
        unsafe { crate::__torajs_anyv_rc_dec(self.0) };
    }
}

/// GetOptionsObject + mode + (longest) padding-option — the shared
/// head of both statics. `None` = pending throw.
pub(crate) unsafe fn zip_parse_options(options: AnyValue) -> Option<(u64, Padding)> {
    unsafe {
        if options != VALUE_UNDEFINED && !av_is_object(options) {
            __torajs_throw_type_error(c"Iterator.zip options is not an object".as_ptr());
            return None;
        }
        let mut mode = ZIP_MODE_SHORTEST;
        if options != VALUE_UNDEFINED {
            let mode_av = get_option(options, b"mode")?;
            if mode_av != VALUE_UNDEFINED {
                let parsed = if !av_is_string(mode_av) {
                    None
                } else if str_av_eq(mode_av, b"shortest") {
                    Some(ZIP_MODE_SHORTEST)
                } else if str_av_eq(mode_av, b"longest") {
                    Some(ZIP_MODE_LONGEST)
                } else if str_av_eq(mode_av, b"strict") {
                    Some(ZIP_MODE_STRICT)
                } else {
                    None
                };
                crate::__torajs_anyv_rc_dec(mode_av);
                let Some(parsed) = parsed else {
                    __torajs_throw_type_error(c"Iterator.zip mode is invalid".as_ptr());
                    return None;
                };
                mode = parsed;
            }
        }
        let mut padding = Padding(VALUE_UNDEFINED);
        if mode == ZIP_MODE_LONGEST && options != VALUE_UNDEFINED {
            padding = Padding(get_option(options, b"padding")?);
            if padding.0 != VALUE_UNDEFINED && !av_is_object(padding.0) {
                __torajs_throw_type_error(c"Iterator.zip padding is not an object".as_ptr());
                return None;
            }
        }
        Some((mode, padding))
    }
}

/// `Get(options, name)`, owned: an accessor's getter (or a proxy's
/// `get` trap) runs with `options` as its receiver. `None` = pending
/// throw.
unsafe fn get_option(options: AnyValue, name: &[u8]) -> Option<AnyValue> {
    unsafe {
        let v = crate::set_like::get_prop(options, name);
        if __torajs_throw_check() != 0 {
            crate::__torajs_anyv_rc_dec(v);
            return None;
        }
        Some(v)
    }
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
