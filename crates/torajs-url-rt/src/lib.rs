//! The runtime kernels behind the global `URL` class a program
//! gets as injected TypeScript; the parsing itself is `torajs-url`.
//!
//! - `__torajs_url_parse(input, base, flags)` runs the URL
//!   constructor's parse and answers the href of the result.
//! - `__torajs_url_part(href, which)` reads one component of a URL the
//!   first kernel produced, by [`Part`] index.
//! - `__torajs_url_inspect(href)` is what `console.log` prints for
//!   that URL ([`inspect()`]).
//! - `__torajs_url_set(href, which, value)` runs one of the
//!   interface's setters and answers the new href ([`set`]).
//! - `__torajs_url_form_decode(s)` / `__torajs_url_form_encode(s)`
//!   decode or encode one name or value of the
//!   `application/x-www-form-urlencoded` list a `URLSearchParams`
//!   holds ([`params`]); `__torajs_url_form_pairs(pairs)` the list of a
//!   `string[][]` serialized.
//!
//! The parse kernel raises the constructor's `TypeError`s itself, as a
//! pending throw the caller's throw check picks up, so a program that
//! never throws one does not construct an error object anywhere. A URL
//! that depends on a domain needing UTS #46 processing, which the
//! parser does not do, raises one saying so, its origin included (a
//! `blob` URL over such a domain): it is never taken for a success or a
//! failure, and every URL constructed reads and prints all its parts.
//!
//! A class instance holds only its href, which is never empty. Strings
//! go in as the WebIDL `USVString` the interface takes (a lone
//! surrogate becomes U+FFFD); a serialized URL is ASCII, so every
//! answer but the printed form, which holds the decoded query, is a
//! Latin-1 string.
//!
//! A URL the compiler cannot see at a print site (held in an `any`
//! value, a field, a collection) reaches the runtime's value printer,
//! which asks the class's inspect hook for the block after the name:
//! `__torajs_url_inspect_install(class_tag, boxed)` adds that hook for
//! the class and for each subclass, once at program start, and
//! `__torajs_url_params_inspect_install(class_tag)` the one for
//! `URLSearchParams`.
//!
//! The archive is its own: only a program that names a kernel links it.

use core::ffi::{c_char, c_void};

use torajs_abi::obj::FIELDS_OFF;
use torajs_abi::str::STR_HDR_SIZE;

mod inspect;
mod kernel;
pub mod params;

pub use inspect::{inspect, inspect_body};
pub use kernel::{Parsed, Part, Setter, parse, part, set, usv_in_place};

/// `flags` of `__torajs_url_parse`: `base` is given.
pub const HAS_BASE: u32 = 1;
/// `flags` of `__torajs_url_parse`: an input that is not a URL raises
/// the constructor's `TypeError` instead of answering `""`.
pub const THROW_INVALID: u32 = 2;

const INVALID: &core::ffi::CStr = c"Invalid URL";
const UNDECIDED: &core::ffi::CStr =
    c"Invalid URL: international domain names are not supported yet";

#[cfg(not(test))]
unsafe extern "C" {
    /// torajs-str: the WTF-8 spelling of any string cell into
    /// `buf[..cap]`, answering its full length.
    fn __torajs_str_wtf8_into(s: *const u8, buf: *mut u8, cap: u32) -> u32;
    fn __torajs_str_alloc_pooled(len: u64) -> *mut u8;
    /// torajs-str: a fresh string cell holding the UTF-8 `src[..len]`.
    fn __torajs_str_alloc(src: *const u8, len: i64) -> *mut u8;
    /// torajs-throw: record a pending `TypeError`.
    fn __torajs_throw_type_error(msg: *const c_char);
    /// torajs-meta: instances wearing `class_tag` print their block
    /// through `body`.
    fn __torajs_struct_inspect_hook_add(class_tag: u32, body: Body, cut: *const u8, cut_len: usize);
    /// torajs-io: `buf[..len]` to the printer's output.
    fn __torajs_io_write_out(buf: *const u8, len: u64);
    /// torajs-anyvalue: prints the value `v` as it prints inside another
    /// value, at the column `indent`.
    fn __torajs_print_anyv_inline_at(v: u64, indent: u32);
    /// torajs-anyvalue: the printer's line-width estimate.
    fn __torajs_inspect_line_reset(cols: u32);
    fn __torajs_inspect_line_add(n: u32);
    /// torajs-arr: an empty `any[]`, and one with `value` appended (the
    /// array takes the reference).
    fn __torajs_arr_alloc_any(cap: u64) -> *mut u8;
    fn __torajs_arr_push_any(arr: *mut c_void, tag: u64, value: u64) -> *mut u8;
    /// torajs-value-drop: releases a reference to a heap cell.
    fn __torajs_value_drop_heap(p: *mut c_void);
}

/// An inspect hook: writes the block of `cell`, printed at `indent`.
type Body = unsafe extern "C" fn(cell: *const c_void, indent: u32);

#[cfg(test)]
unsafe extern "C" fn __torajs_struct_inspect_hook_add(
    _class_tag: u32,
    _body: Body,
    _cut: *const u8,
    _cut_len: usize,
) {
    panic!("torajs-url-rt test stub: __torajs_struct_inspect_hook_add");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_io_write_out(_buf: *const u8, _len: u64) {
    panic!("torajs-url-rt test stub: __torajs_io_write_out");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_print_anyv_inline_at(_v: u64, _indent: u32) {
    panic!("torajs-url-rt test stub: __torajs_print_anyv_inline_at");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_inspect_line_reset(_cols: u32) {
    panic!("torajs-url-rt test stub: __torajs_inspect_line_reset");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_inspect_line_add(_n: u32) {
    panic!("torajs-url-rt test stub: __torajs_inspect_line_add");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_arr_alloc_any(_cap: u64) -> *mut u8 {
    panic!("torajs-url-rt test stub: __torajs_arr_alloc_any");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_arr_push_any(_arr: *mut c_void, _tag: u64, _value: u64) -> *mut u8 {
    panic!("torajs-url-rt test stub: __torajs_arr_push_any");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_value_drop_heap(_p: *mut c_void) {
    panic!("torajs-url-rt test stub: __torajs_value_drop_heap");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_str_wtf8_into(_s: *const u8, _buf: *mut u8, _cap: u32) -> u32 {
    panic!("torajs-url-rt test stub: __torajs_str_wtf8_into");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_str_alloc_pooled(_len: u64) -> *mut u8 {
    panic!("torajs-url-rt test stub: __torajs_str_alloc_pooled");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_str_alloc(_src: *const u8, _len: i64) -> *mut u8 {
    panic!("torajs-url-rt test stub: __torajs_str_alloc");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_throw_type_error(_msg: *const c_char) {
    panic!("torajs-url-rt test stub: __torajs_throw_type_error");
}

/// Parse `input`, against `base` when `flags` has [`HAS_BASE`]: the
/// href, or `""` for an input that is not a URL unless `flags` has
/// [`THROW_INVALID`]. A raise answers null.
///
/// # Safety
/// `input` and `base` are live string cells; the string and throw
/// runtimes must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_url_parse(
    input: *const u8,
    base: *const u8,
    flags: f64,
) -> *mut u8 {
    let flags = flags as u32;
    let input = unsafe { usv(input) };
    let base = (flags & HAS_BASE != 0).then(|| unsafe { usv(base) });
    match parse(&input, base.as_deref()) {
        Parsed::Href(href) => unsafe { alloc_ascii(&href) },
        Parsed::Invalid if flags & THROW_INVALID == 0 => unsafe { alloc_ascii("") },
        Parsed::Invalid => unsafe { raise(INVALID) },
        Parsed::Undecided => unsafe { raise(UNDECIDED) },
    }
}

/// The component `which` (a [`Part`] index) of `href`; `""` for an
/// index that names none.
///
/// # Safety
/// `href` is a live string cell [`__torajs_url_parse`] answered; the
/// string runtime must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_url_part(href: *const u8, which: f64) -> *mut u8 {
    let href = unsafe { usv(href) };
    let text = Part::from_index(which as i64).map(|p| part(&href, p));
    unsafe { alloc_ascii(text.as_deref().unwrap_or("")) }
}

/// The printed form of `href` ([`inspect()`]).
///
/// # Safety
/// `href` is a live string cell [`__torajs_url_parse`] answered; the
/// string runtime must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_url_inspect(href: *const u8) -> *mut u8 {
    let text = inspect(&unsafe { usv(href) });
    unsafe { __torajs_str_alloc(text.as_ptr(), text.len() as i64) }
}

/// The setter `which` (a [`Setter`] index) of the URL `href` run with
/// `value`: the new href. Raises the `TypeError` of an `href` value that
/// is not a URL, and of a change the parser cannot decide; a raise
/// answers null.
///
/// # Safety
/// `href` is a live string cell [`__torajs_url_parse`] answered and
/// `value` a live string cell; the string and throw runtimes must be
/// usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_url_set(
    href: *const u8,
    which: f64,
    value: *const u8,
) -> *mut u8 {
    let Some(which) = Setter::from_index(which as i64) else {
        debug_assert!(false, "no setter {which}");
        return unsafe { alloc_ascii("") };
    };
    match set(&unsafe { usv(href) }, which, &unsafe { usv(value) }) {
        Parsed::Href(href) => unsafe { alloc_ascii(&href) },
        Parsed::Invalid => unsafe { raise(INVALID) },
        Parsed::Undecided => unsafe { raise(UNDECIDED) },
    }
}

/// One name or value of a form-urlencoded list, decoded.
///
/// # Safety
/// `s` is a live string cell; the string runtime must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_url_form_decode(s: *const u8) -> *mut u8 {
    let text = params::decode(&unsafe { usv(s) });
    unsafe { __torajs_str_alloc(text.as_ptr(), text.len() as i64) }
}

/// One name or value encoded as a form-urlencoded list holds it.
///
/// # Safety
/// `s` is a live string cell; the string runtime must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_url_form_encode(s: *const u8) -> *mut u8 {
    unsafe { alloc_ascii(&params::encode(&usv(s))) }
}

/// The name-value list of `new URLSearchParams(pairs)` for a `string[][]`
/// `pairs`, serialized. Raises a `TypeError` for an element that is not
/// a pair; a raise answers null.
///
/// # Safety
/// `pairs` is a live array cell of string arrays; the string and throw
/// runtimes must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_url_form_pairs(pairs: *const u8) -> *mut u8 {
    match unsafe { params::pairs_of(pairs) } {
        Ok(list) => unsafe { alloc_ascii(&torajs_url::form::serialize(&list)) },
        Err(params::PairsError::NotPair) => unsafe {
            raise(c"Each query pair must be an iterable [name, value] tuple")
        },
        Err(params::PairsError::Dynamic) => unsafe {
            raise(c"not yet supported: URLSearchParams pairs held in a dynamic array")
        },
    }
}

/// Add the inspect hook for the class `class_tag`: the `URL` class or
/// a subclass of it. `boxed` is 1 when the instance's first field is
/// the object holding the href (the class a program that reads
/// `searchParams` gets), 0 when it is the href.
///
/// # Safety
/// The printer's hook registry must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_url_inspect_install(class_tag: i64, boxed: i64) {
    let body = if boxed != 0 { print_boxed } else { print_body };
    unsafe { __torajs_struct_inspect_hook_add(class_tag as u32, body, core::ptr::null(), 0) };
}

/// Add the inspect hook for the class `class_tag`, the
/// `URLSearchParams` class or a subclass of it.
///
/// # Safety
/// The printer's hook registry must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_url_params_inspect_install(class_tag: i64) {
    const CUT: &[u8] = b"[URLSearchParams ...]";
    let body = params::print_body;
    unsafe { __torajs_struct_inspect_hook_add(class_tag as u32, body, CUT.as_ptr(), CUT.len()) };
}

/// The inspect hook: writes the block of the `URL` instance `cell`,
/// whose first field is its href.
unsafe extern "C" fn print_body(cell: *const c_void, _indent: u32) {
    unsafe { print_href(first_field(cell)) };
}

/// The inspect hook of a `URL` whose first field holds the href in the
/// first field of its own.
unsafe extern "C" fn print_boxed(cell: *const c_void, _indent: u32) {
    let href_box = unsafe { first_field(cell) };
    unsafe { print_href(first_field(href_box.cast())) };
}

unsafe fn print_href(href: *const u8) {
    let text = inspect_body(&unsafe { usv(href) });
    unsafe { __torajs_io_write_out(text.as_ptr(), text.len() as u64) };
}

unsafe fn first_field(cell: *const c_void) -> *const u8 {
    unsafe { cell.cast::<u8>().add(FIELDS_OFF).cast::<*const u8>().read() }
}

/// Record the pending `TypeError` `msg`; the caller's throw check
/// leaves before anything reads the null answered.
unsafe fn raise(msg: &core::ffi::CStr) -> *mut u8 {
    unsafe { __torajs_throw_type_error(msg.as_ptr()) };
    core::ptr::null_mut()
}

/// A string cell as the `USVString` WebIDL converts it to.
pub(crate) unsafe fn usv(s: *const u8) -> String {
    let len = unsafe { __torajs_str_wtf8_into(s, core::ptr::null_mut(), 0) };
    let mut bytes = vec![0u8; len as usize];
    unsafe { __torajs_str_wtf8_into(s, bytes.as_mut_ptr(), len) };
    usv_in_place(&mut bytes);
    // SAFETY: WTF-8 differs from UTF-8 only in its surrogate code
    // points, which `usv_in_place` has replaced
    unsafe { String::from_utf8_unchecked(bytes) }
}

/// A fresh Latin-1 string cell holding the ASCII `text`.
unsafe fn alloc_ascii(text: &str) -> *mut u8 {
    debug_assert!(text.is_ascii());
    let s = unsafe { __torajs_str_alloc_pooled(text.len() as u64) };
    if !text.is_empty() {
        unsafe {
            core::ptr::copy_nonoverlapping(text.as_ptr(), s.add(STR_HDR_SIZE), text.len());
        }
    }
    s
}
