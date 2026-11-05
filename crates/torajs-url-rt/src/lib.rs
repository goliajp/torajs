//! The two runtime kernels behind the global `URL` class a program
//! gets as injected TypeScript; the parsing itself is `torajs-url`.
//!
//! - `__torajs_url_parse(input, base, flags)` runs the URL
//!   constructor's parse and answers the href of the result.
//! - `__torajs_url_part(href, which)` reads one component of a URL the
//!   first kernel produced, by [`Part`] index.
//! - `__torajs_url_inspect(href)` is what `console.log` prints for
//!   that URL ([`inspect()`]).
//!
//! The kernels raise the class's `TypeError`s themselves, as a pending
//! throw the caller's throw check picks up, so a program that never
//! throws one does not construct an error object anywhere. An answer
//! that depends on a domain needing UTS #46 processing, which the
//! parser does not do, always raises one saying so: it is never taken
//! for a success or a failure.
//!
//! A class instance holds only its href, which is never empty. Strings
//! go in as the WebIDL `USVString` the interface takes (a lone
//! surrogate becomes U+FFFD); a serialized URL is ASCII, so every
//! answer but the printed form, which holds the decoded query, is a
//! Latin-1 string.
//!
//! The archive is its own: only a program that names a kernel links it.

use core::ffi::c_char;

use torajs_abi::str::STR_HDR_SIZE;

mod inspect;
mod kernel;

pub use inspect::inspect;
pub use kernel::{Parsed, Part, parse, part, usv_in_place};

/// `flags` of `__torajs_url_parse`: `base` is given.
pub const HAS_BASE: u32 = 1;
/// `flags` of `__torajs_url_parse`: an input that is not a URL raises
/// the constructor's `TypeError` instead of answering `""`.
pub const THROW_INVALID: u32 = 2;

const INVALID: &core::ffi::CStr = c"Invalid URL";
const UNDECIDED: &core::ffi::CStr =
    c"Invalid URL: international domain names are not supported yet";
const ORIGIN_UNDECIDED: &core::ffi::CStr =
    c"URL origin: international domain names are not supported yet";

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
/// index that names none. A raise answers null.
///
/// # Safety
/// `href` is a live string cell; the string and throw runtimes must be
/// usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_url_part(href: *const u8, which: f64) -> *mut u8 {
    let href = unsafe { usv(href) };
    let answer = Part::from_index(which as i64).map(|p| part(&href, p));
    match answer {
        Some(Ok(text)) => unsafe { alloc_ascii(&text) },
        Some(Err(_)) => unsafe { raise(ORIGIN_UNDECIDED) },
        None => unsafe { alloc_ascii("") },
    }
}

/// The printed form of `href` ([`inspect()`]); a raise, for an origin
/// the `origin` getter would raise for, answers null.
///
/// # Safety
/// `href` is a live string cell; the string and throw runtimes must be
/// usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_url_inspect(href: *const u8) -> *mut u8 {
    match inspect(&unsafe { usv(href) }) {
        Ok(text) => unsafe { __torajs_str_alloc(text.as_ptr(), text.len() as i64) },
        Err(_) => unsafe { raise(ORIGIN_UNDECIDED) },
    }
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
