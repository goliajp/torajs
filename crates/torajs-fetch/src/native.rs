//! One synchronous GET through the host's HTTP client
//! (`torajs_syscall::http_send`), settled into the promise `fetch`
//! returns.
//!
//! Cross-tier externs (`__torajs_str_alloc_*`, `__torajs_rc_dec`,
//! `__torajs_value_drop_heap`, the promise and throw entry points)
//! resolve at `tr build` link time against the other staticlibs.

use core::ffi::{c_char, c_void};
use std::ffi::CString;
use torajs_abi::HeapHeader;
use torajs_abi::promise::REPR_HEAP;

use crate::{RESPONSE_BODY_OFF, RESPONSE_SIZE, RESPONSE_STATUS_OFF, TAG_RESPONSE};

unsafe extern "C" {
    fn __torajs_str_alloc_latin1(src: *const u8, len: i64) -> *mut u8;
    fn __torajs_rc_dec(p: *mut c_void) -> i32;
    fn __torajs_value_drop_heap(p: *mut c_void);
    fn __torajs_promise_alloc_fulfilled_heap_repr(value: i64, repr: i64) -> *mut c_void;
    fn __torajs_async_rejected(tag: i64, value: i64) -> *mut c_void;
    fn __torajs_throw_type_error(msg: *const c_char);
    fn __torajs_throw_take_tag() -> i64;
    fn __torajs_throw_take() -> i64;
}

const STR_HDR_SIZE: usize = torajs_abi::str::STR_HDR_SIZE;

// ---- Helpers ----

/// A tora Str's payload as the C string handed to the host's HTTP
/// client, cut at its first NUL as a C reader would cut it.
unsafe fn str_to_cstring(str_ptr: *const c_void) -> CString {
    let bytes: &[u8] = if str_ptr.is_null() {
        &[]
    } else {
        let len = unsafe { *((str_ptr as *const u8).add(8) as *const u32) } as usize;
        unsafe { core::slice::from_raw_parts((str_ptr as *const u8).add(STR_HDR_SIZE), len) }
    };
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let mut out = Vec::with_capacity(end + 1);
    out.extend_from_slice(&bytes[..end]);
    out.push(0);
    // SAFETY: cut before the first NUL and terminated with one
    unsafe { CString::from_vec_with_nul_unchecked(out) }
}

/// Layout of the Response heap block (24 bytes, alignment of u64).
pub(crate) fn response_layout() -> std::alloc::Layout {
    // SAFETY: compile-time-const size (24) + align (8) satisfy Layout
    // invariants. Unchecked ctor avoids pulling Rust's Layout::Err
    // formatting path into the user binary (polish A3).
    unsafe { std::alloc::Layout::from_size_align_unchecked(RESPONSE_SIZE, 8) }
}

/// Initialize a freshly-allocated Response block at `block` with
/// `status` and `body_str_ptr`. Sets header to refcount=1 +
/// type_tag=TAG_RESPONSE.
///
/// # Safety
///
/// `block` must point at a writable RESPONSE_SIZE-byte allocation
/// with at least 8-byte alignment.
pub(crate) unsafe fn init_response(block: *mut u8, status: i64, body_str_ptr: *mut c_void) {
    unsafe {
        let h = block as *mut HeapHeader;
        (*h).refcount = 1;
        (*h).type_tag = TAG_RESPONSE;
        (*h).flags = 0;
        *(block.add(RESPONSE_STATUS_OFF) as *mut i64) = status;
        *(block.add(RESPONSE_BODY_OFF) as *mut *mut c_void) = body_str_ptr;
    }
}

unsafe fn alloc_response(status: i64, body_str_ptr: *mut c_void) -> *mut c_void {
    let layout = response_layout();
    let block = unsafe { std::alloc::alloc(layout) };
    if block.is_null() {
        return core::ptr::null_mut();
    }
    unsafe { init_response(block, status, body_str_ptr) };
    block as *mut c_void
}

// ---- Public extern API ----

/// `fetch(url)` runtime entrypoint. `url_str_ptr` is a tora `*Str`.
/// Returns the `Promise<Response>` that `fetch` answers: fulfilled
/// with a heap `Response*` once a response came back; rejected with a
/// TypeError when none did (DNS, connect, TLS, a host with no HTTP
/// client ...), the way the Fetch standard's `fetch()` rejects on a
/// network error.
///
/// # Safety
///
/// `url_str_ptr` is null or a live `*Str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_fetch_sync(url_str_ptr: *mut c_void) -> *mut c_void {
    let url = unsafe { str_to_cstring(url_str_ptr) };
    let req = torajs_syscall::HttpRequest {
        url: &url,
        method: c"GET",
        headers: &[],
        body: None,
    };
    let mut resp = torajs_syscall::HttpResponse::default();
    match torajs_syscall::http_send(&req, &mut resp) {
        Ok(()) => {}
        Err(err) => unsafe {
            __torajs_throw_type_error(crate::network_error::message(err, &url).as_ptr());
            let tag = __torajs_throw_take_tag();
            return __torajs_async_rejected(tag, __torajs_throw_take());
        },
    }
    let body = resp.body;
    // the bytes as Latin-1 units; past the longest Str, a RangeError
    let body = unsafe { __torajs_str_alloc_latin1(body.as_ptr(), body.len() as i64) };
    let response = unsafe { alloc_response(resp.status, body as *mut c_void) };
    // stamped, so a handler that takes `any` knows how to box it
    unsafe { __torajs_promise_alloc_fulfilled_heap_repr(response as i64, REPR_HEAP as i64) }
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
/// `__torajs_fetch_sync`.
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
