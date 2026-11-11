//! One synchronous request through the host's HTTP client
//! (`torajs_syscall::http_send`), settled into the promise the injected
//! `fetch` builds its `Response` from ([`crate::exchange`] has the
//! shapes that cross), or, for a `fetch` the injection left free, into
//! the promise of a native `Response` cell.
//!
//! Cross-tier externs (`__torajs_str_alloc`, `__torajs_rc_dec`,
//! `__torajs_value_drop_heap`, the promise and throw entry points)
//! resolve at `tr build` link time against the other staticlibs.

use core::ffi::{c_char, c_void};
use std::ffi::{CStr, CString};
use torajs_abi::HeapHeader;
use torajs_abi::promise::{REPR_HEAP, REPR_STR};

use crate::exchange;
use crate::{RESPONSE_BODY_OFF, RESPONSE_STATUS_OFF, TAG_RESPONSE};

unsafe extern "C" {
    fn __torajs_str_alloc(src: *const u8, len: i64) -> *mut u8;
    fn __torajs_str_alloc_latin1(src: *const u8, len: i64) -> *mut u8;
    fn __torajs_rc_dec(p: *mut c_void) -> i32;
    fn __torajs_value_drop_heap(p: *mut c_void);
    fn __torajs_promise_alloc_fulfilled_heap_repr(value: i64, repr: i64) -> *mut c_void;
    fn __torajs_async_rejected(tag: i64, value: i64) -> *mut c_void;
    fn __torajs_throw_type_error(msg: *const c_char);
    fn __torajs_throw_take_tag() -> i64;
    fn __torajs_throw_take() -> i64;
}

/// Bytes as a C string, cut at the first NUL as a C reader would cut
/// them.
fn c_string(mut bytes: Vec<u8>) -> CString {
    if let Some(end) = bytes.iter().position(|&b| b == 0) {
        bytes.truncate(end);
    }
    // SAFETY: cut before the first NUL
    unsafe { CString::from_vec_unchecked(bytes) }
}

/// Layout of the Response heap block (24 bytes, alignment of u64).
pub(crate) fn response_layout() -> std::alloc::Layout {
    // SAFETY: compile-time-const size (24) + align (8) satisfy Layout
    // invariants. Unchecked ctor avoids pulling Rust's Layout::Err
    // formatting path into the user binary (polish A3).
    unsafe { std::alloc::Layout::from_size_align_unchecked(crate::RESPONSE_SIZE, 8) }
}

/// A fresh Response cell holding `status` and `body`, refcount 1.
unsafe fn alloc_response(status: i64, body: *mut c_void) -> *mut c_void {
    let block = unsafe { std::alloc::alloc(response_layout()) };
    if block.is_null() {
        return core::ptr::null_mut();
    }
    unsafe {
        let h = block as *mut HeapHeader;
        (*h).refcount = 1;
        (*h).type_tag = TAG_RESPONSE;
        (*h).flags = 0;
        *(block.add(RESPONSE_STATUS_OFF) as *mut i64) = status;
        *(block.add(RESPONSE_BODY_OFF) as *mut *mut c_void) = body;
    }
    block as *mut c_void
}

/// The promise of a network error's TypeError for `url`.
unsafe fn rejected(err: torajs_syscall::HttpError, url: &CStr) -> *mut c_void {
    unsafe {
        __torajs_throw_type_error(crate::network_error::message(err, url).as_ptr());
        let tag = __torajs_throw_take_tag();
        __torajs_async_rejected(tag, __torajs_throw_take())
    }
}

// ---- Public extern API ----

/// The GET a `fetch(url)` the injection left free sends. Returns the
/// promise of a Response cell once a response came back; rejected with
/// a TypeError when none did, as [`__torajs_fetch_sync`]'s is.
///
/// # Safety
///
/// `url` is a live Str (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_fetch_response(url: *mut c_void) -> *mut c_void {
    let url = c_string(unsafe { exchange::wtf8(url) });
    let req = torajs_syscall::HttpRequest {
        url: &url,
        method: c"GET",
        headers: &[],
        body: None,
    };
    let mut resp = torajs_syscall::HttpResponse::default();
    if let Err(err) = torajs_syscall::http_send(&req, &mut resp) {
        return unsafe { rejected(err, &url) };
    }
    let body = resp.body;
    // the bytes as Latin-1 units; past the longest Str, a RangeError
    let body = unsafe { __torajs_str_alloc_latin1(body.as_ptr(), body.len() as i64) };
    let response = unsafe { alloc_response(resp.status, body as *mut c_void) };
    // stamped, so a handler that takes `any` knows how to box it
    unsafe { __torajs_promise_alloc_fulfilled_heap_repr(response as i64, REPR_HEAP as i64) }
}

/// The request the injected `fetch` sends: to `url`, with `method`,
/// the header lines of `headers`, and `body` when `has_body` is not 0.
/// Returns the promise of the response string ([`exchange::encode`])
/// once a response came back; rejected with a TypeError when none did
/// (DNS, connect, TLS, a host with no HTTP client ...), the way the
/// Fetch standard's `fetch()` rejects on a network error.
///
/// # Safety
///
/// `url`, `method`, `headers` and `body` are live Strs (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_fetch_sync(
    url: *mut c_void,
    method: *mut c_void,
    headers: *mut c_void,
    body: *mut c_void,
    has_body: f64,
) -> *mut c_void {
    let url = c_string(unsafe { exchange::wtf8(url) });
    let method = c_string(unsafe { exchange::wtf8(method) });
    let block = exchange::bytes_of_latin1(&unsafe { exchange::wtf8(headers) });
    let lines = exchange::header_lines(&block);
    let line_refs: Vec<&CStr> = lines.iter().map(CString::as_c_str).collect();
    let body = (has_body != 0.0).then(|| exchange::scalar_values(unsafe { exchange::wtf8(body) }));
    let req = torajs_syscall::HttpRequest {
        url: &url,
        method: &method,
        headers: &line_refs,
        body: body.as_deref(),
    };
    let mut resp = torajs_syscall::HttpResponse::default();
    if let Err(err) = torajs_syscall::http_send(&req, &mut resp) {
        return unsafe { rejected(err, &url) };
    }
    let out = exchange::encode(&resp);
    // past the longest Str, a RangeError
    let s = unsafe { __torajs_str_alloc(out.as_ptr(), out.len() as i64) };
    unsafe { __torajs_promise_alloc_fulfilled_heap_repr(s as i64, REPR_STR as i64) }
}

/// Drop hook — called from torajs-value-drop's
/// `__torajs_value_drop_heap` via the `TAG_RESPONSE` case. Releases
/// the body Str (via the generic value_drop_heap path so substrings
/// and interned strings drop correctly) then deallocates the Response
/// block itself.
///
/// # Safety
///
/// `p` is null or a Response pointer previously returned by
/// `__torajs_fetch_response`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_response_drop(p: *mut c_void) {
    if p.is_null() {
        return;
    }
    if unsafe { __torajs_rc_dec(p) } == 0 {
        return;
    }
    let body = unsafe { *((p as *mut u8).add(RESPONSE_BODY_OFF) as *mut *mut c_void) };
    if !body.is_null() {
        unsafe { __torajs_value_drop_heap(body) };
    }
    unsafe { std::alloc::dealloc(p as *mut u8, response_layout()) };
}
