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
//! - A URL the runtime's own client covers ([`client`]: http:// to an
//!   IPv4 literal or localhost, on macOS) goes through torajs-net-rt's
//!   sockets on the event loop and, sent through
//!   `__torajs_fetch_abortable`, can be aborted (`__torajs_fetch_abort`)
//! - Every other one is sent synchronously by the host's HTTP client
//!   (`torajs_syscall::http_send`): libcurl on macOS; Linux provides none
//! - Follow-redirects on (matches Bun)
//! - The body is read whole and decoded as UTF-8 with replacement
//!
//! A `fetch(url)` the injection left free (a program that reads no
//! response headers, nor any member only the injected class has) gets
//! a native `Response` cell instead ([`cell`]): `__torajs_fetch_response`
//! sends the GET and answers the promise of the cell, whose members
//! the typed lane reads off it and the any lane through
//! `torajs-anyvalue`; `__torajs_response_text` reads the body and
//! the drop it installs in torajs-value-drop frees it.

mod cell;
mod client;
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

/// Byte offset of `bodyUsed` (a word) within the Response block.
pub const RESPONSE_USED_OFF: usize = torajs_abi::response::USED_OFF;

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
pub unsafe extern "C" fn __torajs_rc_inc(_p: *mut core::ffi::c_void) {
    panic!("torajs-fetch test stub: __torajs_rc_inc");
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

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_box_pointer(_p: *mut core::ffi::c_void) -> u64 {
    panic!("torajs-fetch test stub: __torajs_anyv_box_pointer");
}

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_frame_result_alloc(_repr: i64) -> *mut core::ffi::c_void {
    panic!("torajs-fetch test stub: __torajs_frame_result_alloc");
}

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_promise_reject_taken(
    _p: *mut core::ffi::c_void,
    _tag: i64,
    _value: i64,
) {
    panic!("torajs-fetch test stub: __torajs_promise_reject_taken");
}

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_promise_resolve(_p: *mut core::ffi::c_void, _value: i64) {
    panic!("torajs-fetch test stub: __torajs_promise_resolve");
}

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_promise_drop(_p: *mut core::ffi::c_void) {
    panic!("torajs-fetch test stub: __torajs_promise_drop");
}

/// # Safety
///
/// cargo test link stub: never called, panics if reached. No
/// precondition.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_throw_check() -> i64 {
    panic!("torajs-fetch test stub: __torajs_throw_check");
}

/// cargo test link stub for torajs-anyvalue's face slot.
#[cfg(test)]
#[unsafe(no_mangle)]
pub static __torajs_response_face: core::sync::atomic::AtomicPtr<
    torajs_abi::response::ResponseFace,
> = core::sync::atomic::AtomicPtr::new(core::ptr::null_mut());

/// cargo test link stub for torajs-value-drop's drop slot.
#[cfg(test)]
#[unsafe(no_mangle)]
pub static __torajs_response_drop_slot: core::sync::atomic::AtomicPtr<core::ffi::c_void> =
    core::sync::atomic::AtomicPtr::new(core::ptr::null_mut());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_layout_is_the_abi() {
        // the typed lane loads the members at these offsets, so they
        // are part of the cross-tier ABI
        assert_eq!(RESPONSE_SIZE, 72);
        assert_eq!(RESPONSE_STATUS_OFF, 8);
        assert_eq!(RESPONSE_BODY_OFF, 16);
        assert_eq!(RESPONSE_USED_OFF, 48);
        assert_eq!(TAG_RESPONSE, 9);
    }
}
