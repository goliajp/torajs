//! The runtime's own HTTP client: a request to a URL it covers
//! ([`url`]) goes through torajs-net-rt's sockets on the event loop, so
//! the loop turns while it is in flight and the program can abort it.
//! Every other request goes to the host's client, which blocks.
//!
//! It sends what the host's client sends (a `Host`, `User-Agent` and
//! `Accept` field before the program's own, a `Content-Length` for a
//! body or a POST), follows redirects as fetch does, keeps its limits
//! (30 s in all, 10 s to connect), answers the same response shapes and
//! names failures with the same messages. A redirect to a URL it does
//! not cover is followed by the host's client from there, which blocks
//! the loop; a request the program may abort is rejected there instead,
//! with the TypeError such a URL gets from the start.
//!
//! Each request holds one reference on the promise the kernel answered,
//! which identifies it for [`abort`] (the table [`INFLIGHT`]) until it
//! settles or is aborted.

use core::ffi::{c_char, c_void};
use std::cell::RefCell;
use std::ffi::CStr;

use torajs_abi::promise::{REPR_HEAP, REPR_STR};
use torajs_http1::{Framing, Version, encode_request_head};
use torajs_syscall::{monotonic_hz, monotonic_ticks};

mod hop;
mod url;
pub(crate) use hop::abort;
use url::Target;

unsafe extern "C" {
    fn __torajs_str_alloc(src: *const u8, len: i64) -> *mut u8;
    fn __torajs_frame_result_alloc(repr: i64) -> *mut c_void;
    fn __torajs_promise_resolve(p: *mut c_void, value: i64);
    fn __torajs_promise_reject_taken(p: *mut c_void, tag: i64, value: i64);
    fn __torajs_promise_drop(p: *mut c_void);
    fn __torajs_rc_inc(p: *mut c_void);
    fn __torajs_str_drop(s: *mut u8);
    fn __torajs_throw_type_error(msg: *const c_char);
    fn __torajs_throw_check() -> i64;
    fn __torajs_throw_take_tag() -> i64;
    fn __torajs_throw_take() -> i64;
}

/// The host client's limits: the whole request, and each handshake.
const TOTAL_SECS: u64 = 30;
const CONNECT_MS: u64 = 10_000;
/// Redirects followed at most (Fetch §4.4 HTTP-redirect fetch, step 5).
const MAX_REDIRECTS: u32 = 20;
const USER_AGENT: &[u8] = b"torajs/0.6 (libcurl)";

/// What a settled request makes of its response.
#[derive(Clone, Copy)]
pub(crate) enum Settle {
    /// The response string the injected `Response` reads.
    Exchange,
    /// A native Response cell.
    Cell,
}

thread_local! {
    /// The requests in flight on this thread, each by its promise (the
    /// key) and the handle of its current hop.
    static INFLIGHT: RefCell<Vec<(usize, u32)>> = const { RefCell::new(Vec::new()) };
}

/// The handle of the hop the request `key` is on, if it is in flight.
fn hop_of(key: usize) -> Option<u32> {
    INFLIGHT.with_borrow(|v| v.iter().find(|e| e.0 == key).map(|e| e.1))
}

/// Record that the request `key` is on the hop `id`.
fn set_hop(key: usize, id: u32) {
    INFLIGHT.with_borrow_mut(|v| match v.iter_mut().find(|e| e.0 == key) {
        Some(e) => e.1 = id,
        None => v.push((key, id)),
    });
}

/// One request through its hops.
struct Fetch {
    /// One reference ours.
    promise: *mut c_void,
    settle: Settle,
    target: Target,
    method: String,
    /// The program's fields, names lower case.
    fields: Vec<(String, Vec<u8>)>,
    body: Option<Vec<u8>>,
    redirects: u32,
    by: u64,
    /// The program may abort it: the host's client, which cannot be
    /// cancelled, never takes it over.
    abortable: bool,
}

impl Drop for Fetch {
    fn drop(&mut self) {
        if self.promise.is_null() {
            return;
        }
        let key = self.promise as usize;
        INFLIGHT.with_borrow_mut(|v| v.retain(|e| e.0 != key));
        unsafe { __torajs_promise_drop(self.promise) };
    }
}

/// The program's fields of a header block (`name: value` lines), or
/// `None` when one is a field the client writes or frames by itself.
fn fields_of(block: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let mut out = Vec::new();
    for line in block.split(|&b| b == b'\n').filter(|l| !l.is_empty()) {
        let colon = line.iter().position(|&b| b == b':')?;
        let name = core::str::from_utf8(&line[..colon])
            .ok()?
            .to_ascii_lowercase();
        let value = &line[colon + 1..];
        let value = value.strip_prefix(b" ").unwrap_or(value);
        const OWN: [&str; 6] = [
            "host",
            "content-length",
            "transfer-encoding",
            "connection",
            "expect",
            "upgrade",
        ];
        if OWN.contains(&name.as_str()) {
            return None;
        }
        out.push((name, value.to_vec()));
    }
    Some(out)
}

impl Fetch {
    /// The request's bytes for this hop, or `None` when HTTP cannot
    /// carry them as they are.
    fn bytes(&self) -> Option<Vec<u8>> {
        let mut fields: Vec<(&str, &[u8])> = vec![("Host", self.target.authority.as_slice())];
        let has = |n: &str| self.fields.iter().any(|f| f.0 == n);
        if !has("user-agent") {
            fields.push(("User-Agent", USER_AGENT));
        }
        if !has("accept") {
            fields.push(("Accept", &b"*/*"[..]));
        }
        fields.extend(self.fields.iter().map(|(n, v)| (n.as_str(), v.as_slice())));
        let framing = match &self.body {
            Some(b) => Framing::Length(b.len() as u64),
            None if self.method == "POST" => Framing::Length(0),
            None => Framing::Unframed,
        };
        let target = core::str::from_utf8(&self.target.path).ok()?;
        let mut out = Vec::new();
        encode_request_head(
            &mut out,
            &self.method,
            target,
            Version::Http11,
            &fields,
            framing,
        )
        .ok()?;
        out.extend_from_slice(self.body.as_deref().unwrap_or_default());
        Some(out)
    }
}

/// Start the request to `url`, if the client covers it: the pending
/// promise of its response as `settle` makes it. `None` leaves the
/// request to the host's client.
///
/// # Safety
/// The promise, string and microtask runtimes must be usable.
pub(crate) unsafe fn start(
    url: &CStr,
    method: &CStr,
    block: &[u8],
    body: Option<&[u8]>,
    settle: Settle,
    abortable: bool,
) -> Option<*mut c_void> {
    let target = Target::parse(url.to_bytes())?;
    let mut fetch = Box::new(Fetch {
        promise: core::ptr::null_mut(),
        settle,
        target,
        method: method.to_str().ok()?.to_owned(),
        fields: fields_of(block)?,
        body: body.map(<[u8]>::to_vec),
        redirects: 0,
        by: monotonic_ticks().saturating_add(TOTAL_SECS * monotonic_hz()),
        abortable,
    });
    let bytes = fetch.bytes()?;
    let repr = match settle {
        Settle::Exchange => REPR_STR,
        Settle::Cell => REPR_HEAP,
    };
    let promise = unsafe { __torajs_frame_result_alloc(repr as i64) };
    // the caller's reference; the first is the request's
    unsafe { __torajs_rc_inc(promise) };
    fetch.promise = promise;
    set_hop(promise as usize, u32::MAX);
    hop::send(fetch, bytes);
    Some(promise)
}
