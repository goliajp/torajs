//! `fetch` HTTP client substrate for the torajs AOT TypeScript
//! runtime.
//!
//! The injected `fetch` hands `__torajs_fetch_sync` the URL, the
//! method, the header lines and the body, and gets back the promise of
//! one string holding the response's status, URL, reason phrase,
//! headers and body ([`exchange`] has both shapes), from which it
//! builds its `Response`; the promise rejects with a TypeError when no
//! response came back (a network error, or a host that provides no
//! HTTP client).
//!
//! ## Scope
//!
//! - Synchronous (no suspending fetch yet)
//! - Sent by the host's HTTP client (`torajs_syscall::http_send`):
//!   libcurl on macOS; Linux provides none
//! - Follow-redirects on (matches Bun)
//! - The body is read whole and decoded as UTF-8 with replacement
//!
//! The 24-byte `Response` heap block below and its drop hook are what
//! `fetch` answered before the `Response` class:
//!
//! ```text
//! Response (24 bytes)
//!   +0..7   : universal heap header (refcount + type_tag=9 + flags)
//!   +8      : status i64 (HTTP code)
//!   +16     : body *Str
//! ```

mod exchange;
mod native;
mod network_error;
mod not_capable;

// ---- Public constants shared with the native impl module ----

/// `__TORAJS_TAG_RESPONSE` — heap header type tag for Response.
/// Matches torajs-value-drop's `value_drop_heap` dispatch on tag=9.
pub const TAG_RESPONSE: u16 = torajs_abi::Tag::Response as u16;

/// Total Response heap block size in bytes.
pub const RESPONSE_SIZE: usize = torajs_abi::response::SIZE;

/// Byte offset of `status` (i64) within the Response block.
pub const RESPONSE_STATUS_OFF: usize = torajs_abi::response::STATUS_OFF;

/// Byte offset of `body` (*Str) within the Response block.
pub const RESPONSE_BODY_OFF: usize = torajs_abi::response::BODY_OFF;

// Cross-tier extern stubs for cargo unit tests — real symbols
// live in sibling staticlibs (torajs-str + torajs-rc) at
// `tr build` link time. cargo test for
// torajs-fetch doesn't link those, so panicking stubs keep the
// test binary linking clean. Same pattern as torajs-promise /
// torajs-regex / torajs-cycle test stubs.

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_alloc_latin1(_src: *const u8, _len: i64) -> *mut u8 {
    panic!(
        "torajs-fetch test stub: __torajs_str_alloc_latin1 should not be called from cargo test"
    );
}

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_alloc(_src: *const u8, _len: i64) -> *mut u8 {
    panic!("torajs-fetch test stub: __torajs_str_alloc");
}

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_wtf8_into(_s: *const u8, _buf: *mut u8, _cap: u32) -> u32 {
    panic!("torajs-fetch test stub: __torajs_str_wtf8_into");
}

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_rc_dec(_p: *mut core::ffi::c_void) -> i32 {
    panic!("torajs-fetch test stub: __torajs_rc_dec should not be called from cargo test");
}

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_value_drop_heap(_p: *mut core::ffi::c_void) {
    panic!("torajs-fetch test stub: __torajs_value_drop_heap should not be called from cargo test");
}

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_promise_alloc_fulfilled_heap_repr(
    _v: i64,
    _repr: i64,
) -> *mut core::ffi::c_void {
    panic!("torajs-fetch test stub: __torajs_promise_alloc_fulfilled_heap_repr");
}

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_async_rejected(_tag: i64, _v: i64) -> *mut core::ffi::c_void {
    panic!("torajs-fetch test stub: __torajs_async_rejected");
}

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_throw_type_error(_msg: *const core::ffi::c_char) {
    panic!("torajs-fetch test stub: __torajs_throw_type_error");
}

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_throw_take_tag() -> i64 {
    panic!("torajs-fetch test stub: __torajs_throw_take_tag");
}

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_throw_take() -> i64 {
    panic!("torajs-fetch test stub: __torajs_throw_take");
}

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_drop(_s: *mut u8) {
    panic!("torajs-fetch test stub: __torajs_str_drop");
}

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_make_error(_m: *mut core::ffi::c_void) -> *mut core::ffi::c_void {
    panic!("torajs-fetch test stub: __torajs_make_error");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_layout_matches_c_port() {
        // The Response heap block layout is fixed at 24 bytes:
        //   header 8 + status 8 + body_ptr 8.
        // ssa_lower reads `.status` at +8 and `.text()` body at +16,
        // so the offsets are part of the cross-tier ABI.
        assert_eq!(RESPONSE_SIZE, 24);
        assert_eq!(RESPONSE_STATUS_OFF, 8);
        assert_eq!(RESPONSE_BODY_OFF, 16);
        assert_eq!(TAG_RESPONSE, 9);
    }
}
