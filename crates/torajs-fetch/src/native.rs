//! One synchronous request through the host's HTTP client
//! (`torajs_syscall::http_send`), settled into the promise the injected
//! `fetch` builds its `Response` from ([`crate::exchange`] has the
//! shapes that cross).
//!
//! Cross-tier externs (`__torajs_str_alloc`, the promise and throw
//! entry points) resolve at `tr build` link time against the other staticlibs.

use core::ffi::{c_char, c_void};
use std::ffi::{CStr, CString};
use torajs_abi::promise::REPR_STR;

use crate::client::{self, Settle};
use crate::exchange;

unsafe extern "C" {
    fn __torajs_str_alloc(src: *const u8, len: i64) -> *mut u8;
    fn __torajs_promise_alloc_fulfilled_heap_repr(value: i64, repr: i64) -> *mut c_void;
    fn __torajs_async_rejected(tag: i64, value: i64) -> *mut c_void;
    fn __torajs_throw_type_error(msg: *const c_char);
    fn __torajs_throw_take_tag() -> i64;
    fn __torajs_throw_take() -> i64;
}

/// Bytes as a C string, cut at the first NUL as a C reader would cut
/// them.
pub(crate) fn c_string(mut bytes: Vec<u8>) -> CString {
    if let Some(end) = bytes.iter().position(|&b| b == 0) {
        bytes.truncate(end);
    }
    // SAFETY: cut before the first NUL
    unsafe { CString::from_vec_unchecked(bytes) }
}

/// The promise of a network error's TypeError for `url`.
pub(crate) unsafe fn rejected(err: torajs_syscall::HttpError, url: &CStr) -> *mut c_void {
    unsafe {
        __torajs_throw_type_error(crate::network_error::message(err, url).as_ptr());
        let tag = __torajs_throw_take_tag();
        __torajs_async_rejected(tag, __torajs_throw_take())
    }
}

/// The promise of a TypeError with `msg`.
unsafe fn refused(msg: &CStr) -> *mut c_void {
    unsafe {
        __torajs_throw_type_error(msg.as_ptr());
        let tag = __torajs_throw_take_tag();
        __torajs_async_rejected(tag, __torajs_throw_take())
    }
}

/// `flags` of [`__torajs_fetch_sync`] and [`__torajs_fetch_abortable`]:
/// the request has a body.
pub const HAS_BODY: u32 = 1;

/// The request the kernels take: URL, method, header block and body.
struct Sent {
    url: CString,
    method: CString,
    block: Vec<u8>,
    body: Option<Vec<u8>>,
}

impl Sent {
    /// # Safety
    /// `url`, `method`, `headers` and `body` are live Strs (borrowed).
    unsafe fn of(
        url: *mut c_void,
        method: *mut c_void,
        headers: *mut c_void,
        body: *mut c_void,
        flags: f64,
    ) -> Sent {
        let flags = flags as u32;
        Sent {
            url: c_string(unsafe { exchange::wtf8(url) }),
            method: c_string(unsafe { exchange::wtf8(method) }),
            block: exchange::bytes_of_latin1(&unsafe { exchange::wtf8(headers) }),
            body: (flags & HAS_BODY != 0)
                .then(|| exchange::scalar_values(unsafe { exchange::wtf8(body) })),
        }
    }
}

// ---- Public extern API ----

/// The request the injected `fetch` sends: to `url`, with `method`,
/// the header lines of `headers`, and `body` when `flags` has
/// [`HAS_BODY`]. Returns the promise of the response string
/// ([`exchange::encode`]) once a response came back; rejected with a
/// TypeError when none did (DNS, connect, TLS, a host with no HTTP
/// client ...), the way the Fetch standard's `fetch()` rejects on a
/// network error. A URL the runtime's own client covers answers the
/// promise pending ([`crate::client`]).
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
    flags: f64,
) -> *mut c_void {
    let Sent {
        url,
        method,
        block,
        body,
    } = unsafe { Sent::of(url, method, headers, body, flags) };
    let own = unsafe { client::start(&url, &method, &block, body.as_deref(), Settle::Exchange) };
    if let Some(p) = own {
        return p;
    }
    let lines = exchange::header_lines(&block);
    let line_refs: Vec<&CStr> = lines.iter().map(CString::as_c_str).collect();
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

/// The request of an injected `fetch` whose init has a signal not
/// aborted yet, its arguments as [`__torajs_fetch_sync`] takes them. A
/// URL the runtime's own client covers answers the promise pending: it
/// settles once the response's head is whole, and
/// [`__torajs_fetch_body`] hands over the promise of the body. Any
/// other URL is refused with a TypeError, as the host's client cannot
/// be cancelled.
///
/// # Safety
///
/// `url`, `method`, `headers` and `body` are live Strs (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_fetch_abortable(
    url: *mut c_void,
    method: *mut c_void,
    headers: *mut c_void,
    body: *mut c_void,
    flags: f64,
) -> *mut c_void {
    let sent = unsafe { Sent::of(url, method, headers, body, flags) };
    let own = unsafe {
        client::start_abortable(&sent.url, &sent.method, &sent.block, sent.body.as_deref())
    };
    match own {
        Some(p) => p,
        None => unsafe { refused(c"fetch signal is not supported yet") },
    }
}

/// Abort the request whose promise `p` the kernel answered: its socket
/// closes and `p` stays pending for good, for the injected `fetch` to
/// reject its own promise with the signal's reason; the reactions
/// waiting on `p` are released, as none of them will ever run. Answers
/// 1, or 0 when `p` names no request in flight (it settled, or the
/// host's client sent it).
///
/// # Safety
///
/// `p` is a live promise the caller holds a reference on.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_fetch_abort(p: *mut c_void) -> f64 {
    f64::from(u8::from(unsafe { client::abort(p) }))
}

/// The promise of the body of the request whose promise `p`
/// [`__torajs_fetch_abortable`] answered, taken right after that call: it settles
/// with the body's text once the body is whole, a while after `p`
/// settles with the head, and stays pending when the request fails or
/// is aborted. A pending promise for a request the runtime's own client
/// did not take.
///
/// # Safety
///
/// `p` is any pointer; it is compared, never read.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_fetch_body(p: *mut c_void) -> *mut c_void {
    unsafe { client::body_of(p) }
}
