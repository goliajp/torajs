//! The kernels that build from their operands: padStart / padEnd,
//! replace / replaceAll (a string or a callback replacement, and the
//! replacement read from an `any` slot), split and the split count.
//!
//! A result that copies a view's units in can come out UTF-16 with only
//! Latin-1 units (`"7".padStart(3, "é—a"[2])`); pad and the string
//! replacers hand theirs through [`narrow_result`]. The callback
//! replacers copy no view units: the needle is cut out, not copied.

use core::ffi::c_void;

use torajs_str::split::count::split_count_with;
use torajs_str::split::ops::split_with;
use torajs_str::transform::pad::pad_impl;
use torajs_str::transform::replace_body::{replace_all_impl, replace_fn_inner, replace_impl};

use crate::{ViewArg, narrow_result};

/// `__torajs_str_pad_start` where `s` or `pad` may be a view.
///
/// # Safety
/// `s` and `pad` are live Str or Substr cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_pad_start_v(
    s: *const u8,
    target_len: i64,
    pad: *const u8,
) -> *mut u8 {
    unsafe { narrow_result(pad_impl::<ViewArg>(s, target_len, pad, false)) }
}

/// `__torajs_str_pad_end` where `s` or `pad` may be a view.
///
/// # Safety
/// `s` and `pad` are live Str or Substr cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_pad_end_v(
    s: *const u8,
    target_len: i64,
    pad: *const u8,
) -> *mut u8 {
    unsafe { narrow_result(pad_impl::<ViewArg>(s, target_len, pad, true)) }
}

/// `__torajs_str_replace` where any operand may be a view.
///
/// # Safety
/// All three pointers are live Str or Substr cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_replace_v(
    s: *const u8,
    needle: *const u8,
    repl: *const u8,
) -> *mut u8 {
    unsafe { narrow_result(replace_impl::<ViewArg>(s, needle, repl)) }
}

/// `__torajs_str_replace_all` where any operand may be a view.
///
/// # Safety
/// All three pointers are live Str or Substr cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_replace_all_v(
    s: *const u8,
    needle: *const u8,
    repl: *const u8,
) -> *mut u8 {
    unsafe { narrow_result(replace_all_impl::<ViewArg>(s, needle, repl)) }
}

/// `__torajs_str_replace_fn` with `needle` a Str or a view.
///
/// # Safety
/// `s` is a live Str, `needle` a live Str or Substr, `closure` a live
/// closure cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_replace_fn_v(
    s: *const c_void,
    needle: *const c_void,
    closure: *mut c_void,
) -> *mut c_void {
    unsafe { replace_fn_inner::<ViewArg>(s, needle, closure, false) }
}

/// `__torajs_str_replace_all_fn` with `needle` a Str or a view.
///
/// # Safety
/// As [`__torajs_str_replace_fn_v`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_replace_all_fn_v(
    s: *const c_void,
    needle: *const c_void,
    closure: *mut c_void,
) -> *mut c_void {
    unsafe { replace_fn_inner::<ViewArg>(s, needle, closure, true) }
}

unsafe extern "C" {
    fn __torajs_str_replace_any_repl(
        s: *const c_void,
        n: *const c_void,
        r: u64,
        all: i64,
    ) -> *mut c_void;
}

/// `__torajs_str_replace_any_repl` with `needle` a view. That entry's
/// callback and string legs belong to the `any` lane's crate; the
/// needle, short in practice and this shape rare, is copied out so the
/// plain entry serves it, and nothing of that crate is built in here.
///
/// # Safety
/// `s` is a live Str, `needle` a live Substr; `repl_av` carries a valid
/// AnyValue bit pattern.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_replace_any_repl_v(
    s: *const c_void,
    needle: *const c_void,
    repl_av: u64,
    all: i64,
) -> *mut c_void {
    unsafe {
        let owned = torajs_str::substr_methods::__torajs_substr_to_owned(needle.cast());
        let out = __torajs_str_replace_any_repl(s, owned, repl_av, all);
        torajs_str::str_drop::__torajs_str_drop(owned.cast());
        out
    }
}

/// `__torajs_str_split` with `sep` a Str or a view.
///
/// # Safety
/// `s` is a live Str, `sep` a live Str or Substr.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_split_v(s: *const u8, sep: *const u8) -> *mut u8 {
    unsafe { split_with::<ViewArg>(s, sep) }
}

/// `__torajs_str_split_count` with `sep` a Str or a view.
///
/// # Safety
/// `s` is a live Str, `sep` a live Str or Substr.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_split_count_v(s: *const u8, sep: *const u8) -> i64 {
    unsafe { split_count_with::<ViewArg>(s, sep) }
}
