//! The runtime kernels behind the global `URL` class a program
//! gets as injected TypeScript; the parsing itself is `torajs-url`.
//!
//! - `__torajs_url_parse(input, base, flags)` runs the URL
//!   constructor's parse and answers the href of the result.
//! - `__torajs_url_part(href, which)` reads one component of a URL the
//!   first kernel produced, by [`Part`] index.
//! - `__torajs_url_inspect(href)` is what `console.log` prints for
//!   that URL ([`inspect()`]).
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
//! `__torajs_url_inspect_install(class_tag)` adds that hook for the
//! class and for each subclass, once at program start.
//!
//! The archive is its own: only a program that names a kernel links it.

use core::ffi::{c_char, c_void};

use torajs_abi::obj::FIELDS_OFF;
use torajs_abi::str::STR_HDR_SIZE;

mod inspect;
mod kernel;

pub use inspect::{inspect, inspect_body};
pub use kernel::{Parsed, Part, parse, part, usv_in_place};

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
    fn __torajs_struct_inspect_hook_add(
        class_tag: u32,
        body: unsafe extern "C" fn(cell: *const c_void),
    );
    /// torajs-io: `buf[..len]` to the printer's output.
    fn __torajs_io_write_out(buf: *const u8, len: u64);
}

#[cfg(test)]
unsafe extern "C" fn __torajs_struct_inspect_hook_add(
    _class_tag: u32,
    _body: unsafe extern "C" fn(cell: *const c_void),
) {
    panic!("torajs-url-rt test stub: __torajs_struct_inspect_hook_add");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_io_write_out(_buf: *const u8, _len: u64) {
    panic!("torajs-url-rt test stub: __torajs_io_write_out");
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

/// Add the inspect hook for the class `class_tag`: the `URL` class or
/// a subclass of it.
///
/// # Safety
/// The printer's hook registry must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_url_inspect_install(class_tag: i64) {
    unsafe { __torajs_struct_inspect_hook_add(class_tag as u32, print_body) };
}

/// The inspect hook: writes the block of the `URL` instance `cell`,
/// whose first field is its href.
unsafe extern "C" fn print_body(cell: *const c_void) {
    let href = unsafe { cell.cast::<u8>().add(FIELDS_OFF).cast::<*const u8>().read() };
    let text = inspect_body(&unsafe { usv(href) });
    unsafe { __torajs_io_write_out(text.as_ptr(), text.len() as u64) };
}

/// Record the pending `TypeError` `msg`; the caller's throw check
/// leaves before anything reads the null answered.
unsafe fn raise(msg: &core::ffi::CStr) -> *mut u8 {
    unsafe { __torajs_throw_type_error(msg.as_ptr()) };
    core::ptr::null_mut()
}

/// A string cell as the `USVString` WebIDL converts it to.
unsafe fn usv(s: *const u8) -> String {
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
