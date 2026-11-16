//! One hop of a request: sending it, and what its outcome makes of the
//! request: the next hop of a redirect, the response, or a failure.

use core::ffi::c_void;
use std::ffi::{CStr, CString};

use torajs_net_rt::{Arrival, Failure, Message, Outcome, Request};
use torajs_syscall::{HttpError, HttpResponse};

use super::url::Resolved;
use super::{
    __torajs_promise_abandon, __torajs_promise_reject_taken, __torajs_promise_resolve,
    __torajs_str_alloc, __torajs_str_drop, __torajs_throw_check, __torajs_throw_take,
    __torajs_throw_take_tag, __torajs_throw_type_error,
};
use super::{CONNECT_MS, Fetch, MAX_REDIRECTS, Settle, hop_of, set_hop};
use crate::{cell, exchange, native};

/// What takes a hop's outcome.
pub(super) type Then = unsafe fn(Box<Fetch>, Outcome);

/// Send this hop of `fetch`.
pub(super) fn send(fetch: Box<Fetch>, bytes: Vec<u8>) {
    send_to(fetch, bytes, arrived);
}

/// Send this hop of `fetch`, its outcome to `then`; a request the
/// program may abort asks for its response's head first.
pub(super) fn send_to(fetch: Box<Fetch>, bytes: Vec<u8>, then: Then) {
    let key = fetch.promise as usize;
    let method = fetch.method.clone();
    let req = Request {
        addr: fetch.target.addr,
        port: fetch.target.port,
        method: &method,
        bytes,
        by: fetch.by,
        connect_ms: CONNECT_MS,
        head_first: fetch.abortable(),
    };
    // the sink holds the request: an abort drops it with the sink
    let sink = Box::new(move |o: Outcome| unsafe { then(fetch, o) });
    let id = unsafe { torajs_net_rt::request(req, sink) };
    // the sink never runs inside request(), so the request is in flight
    set_hop(key, id);
}

/// Cancel the request `promise` identifies: its socket closes and the
/// promise stays pending for good, its reactions released, as none of
/// them will ever run. False when it settled already.
///
/// # Safety
/// `promise` is a live promise the caller holds a reference on.
pub(crate) unsafe fn abort(promise: *mut c_void) -> bool {
    let key = promise as usize;
    let Some(id) = hop_of(key) else {
        return false;
    };
    // the sinks drop the request, which lets go of the promises; an
    // outcome already queued goes with them, so nothing settles
    // `promise` after this
    if torajs_net_rt::abort(id).is_none() {
        return false;
    }
    // a settled `promise` (the head is in, the body is cut) is left
    // alone by the callee
    unsafe { __torajs_promise_abandon(promise) };
    true
}

/// A hop's outcome: a redirect to follow, the response, or a failure.
/// The request did not ask for the head first, so the response is
/// whole.
///
/// # Safety
/// Runs from the net source's ready job.
unsafe fn arrived(fetch: Box<Fetch>, outcome: Outcome) {
    let msg = match outcome {
        Ok(Arrival::Whole(msg) | Arrival::Head(msg)) => msg,
        Err(f) => return unsafe { failed(&fetch, f) },
    };
    let status = status_of(&msg);
    let Some(location) = location_of(&msg, status) else {
        let resp = response(&fetch, msg, status);
        unsafe { fulfil(&fetch, &resp) };
        return;
    };
    unsafe { follow(fetch, status, location, send) }
}

/// Reject the request with the TypeError of the failure `f`.
pub(super) unsafe fn failed(fetch: &Fetch, f: Failure) {
    let err = match f {
        Failure::Connect(_) => HttpError::ConnectFailed,
        _ => HttpError::Transport,
    };
    unsafe { reject(fetch, err, &fetch.target.url()) }
}

/// Where a response with `status` redirects to, if it does.
pub(super) fn location_of(msg: &Message, status: i64) -> Option<Vec<u8>> {
    (matches!(status, 301 | 302 | 303 | 307 | 308))
        .then(|| field(msg, b"location"))
        .flatten()
}

/// Follow the redirect with `status` to `location`, its next hop sent
/// through `resend`.
///
/// # Safety
/// Runs from the net source's ready job.
pub(super) unsafe fn follow(
    mut fetch: Box<Fetch>,
    status: i64,
    location: Vec<u8>,
    resend: fn(Box<Fetch>, Vec<u8>),
) {
    fetch.redirects += 1;
    if fetch.redirects > MAX_REDIRECTS {
        return unsafe { reject(&fetch, HttpError::Transport, &fetch.target.url()) };
    }
    // Fetch §4.4 HTTP-redirect fetch, step 12: a POST moved or found,
    // or anything but a GET or HEAD seen other, becomes a GET without
    // its body
    let m = fetch.method.as_str();
    if (matches!(status, 301 | 302) && m == "POST") || (status == 303 && m != "GET" && m != "HEAD")
    {
        fetch.method = String::from("GET");
        fetch.body = None;
        // the request-body-header names
        const BODY: [&str; 4] = [
            "content-encoding",
            "content-language",
            "content-location",
            "content-type",
        ];
        fetch.fields.retain(|f| !BODY.contains(&f.0.as_str()));
    }
    match fetch.target.resolve(&location) {
        Resolved::Covered(next) => {
            // step 13: credentials stay with their origin, the scheme
            // (http on both), host and port as the URLs spell them, so
            // localhost and 127.0.0.1 are two origins
            if next.authority != fetch.target.authority {
                fetch.fields.retain(|f| f.0 != "authorization");
            }
            fetch.target = next;
            match fetch.bytes() {
                Some(bytes) => resend(fetch, bytes),
                None => unsafe { reject(&fetch, HttpError::Transport, &fetch.target.url()) },
            }
        }
        // the host's client cannot be cancelled: a request the program
        // may abort fails rather than block the loop past its abort
        Resolved::Other(_) if fetch.abortable() => unsafe {
            refuse(&fetch, c"fetch signal is not supported yet")
        },
        Resolved::Other(url) => unsafe { hand_over(&fetch, url) },
    }
}

/// Follow a redirect the client does not cover with the host's client,
/// which blocks, and settle with what it answers.
unsafe fn hand_over(fetch: &Fetch, url: Vec<u8>) {
    let url = native::c_string(url);
    let method = native::c_string(fetch.method.clone().into_bytes());
    let mut block = Vec::new();
    for (n, v) in &fetch.fields {
        block.extend_from_slice(n.as_bytes());
        block.extend_from_slice(b": ");
        block.extend_from_slice(v);
        block.push(b'\n');
    }
    let lines = exchange::header_lines(&block);
    let line_refs: Vec<&CStr> = lines.iter().map(CString::as_c_str).collect();
    let req = torajs_syscall::HttpRequest {
        url: &url,
        method: &method,
        headers: &line_refs,
        body: fetch.body.as_deref(),
    };
    let mut resp = HttpResponse::default();
    match torajs_syscall::http_send(&req, &mut resp) {
        Ok(()) => {
            resp.redirects += fetch.redirects;
            unsafe { fulfil(fetch, &resp) };
        }
        Err(err) => unsafe { reject(fetch, err, url.as_bytes()) },
    }
}

/// The status of a response's start line (three digits).
pub(super) fn status_of(msg: &Message) -> i64 {
    (msg.start[0].iter()).fold(0i64, |n, d| n * 10 + i64::from(d.wrapping_sub(b'0')))
}

/// The first value of the field `name`.
fn field(msg: &Message, name: &[u8]) -> Option<Vec<u8>> {
    (msg.headers.iter())
        .find(|h| h.0.eq_ignore_ascii_case(name))
        .map(|h| h.1.clone())
}

/// The response as the host's client reports one: each value trimmed
/// of spaces and tabs.
pub(super) fn response(fetch: &Fetch, msg: Message, status: i64) -> HttpResponse {
    let trim = |v: Vec<u8>| {
        let ws = |b: &u8| *b == b' ' || *b == b'\t';
        let start = v.iter().position(|b| !ws(b)).unwrap_or(v.len());
        let end = v.iter().rposition(|b| !ws(b)).map_or(start, |e| e + 1);
        v[start..end].to_vec()
    };
    let [_, reason, _] = msg.start;
    HttpResponse {
        status,
        status_text: reason,
        url: fetch.target.url(),
        redirects: fetch.redirects,
        headers: msg.headers.into_iter().map(|(n, v)| (n, trim(v))).collect(),
        body: msg.body,
    }
}

/// Fulfil the request's promise with `resp`; false when it rejected
/// instead.
pub(super) unsafe fn fulfil(fetch: &Fetch, resp: &HttpResponse) -> bool {
    let value = match fetch.settle {
        Settle::Exchange => {
            let out = exchange::encode(resp);
            let Some(s) = (unsafe { str_of(out.as_bytes()) }) else {
                unsafe { reject_taken(fetch.promise) };
                return false;
            };
            s as i64
        }
        Settle::Cell => unsafe { cell::made(resp) as i64 },
    };
    unsafe { __torajs_promise_resolve(fetch.promise, value) };
    true
}

/// The Str of the UTF-8 `text`; `None` past the longest Str, with a
/// RangeError pending.
pub(super) unsafe fn str_of(text: &[u8]) -> Option<*mut u8> {
    let s = unsafe { __torajs_str_alloc(text.as_ptr(), text.len() as i64) };
    // past the longest Str, a placeholder under a RangeError
    if unsafe { __torajs_throw_check() } != 0 {
        unsafe { __torajs_str_drop(s) };
        return None;
    }
    Some(s)
}

/// Reject the request's promise with the TypeError of `err` for `url`.
unsafe fn reject(fetch: &Fetch, err: HttpError, url: &[u8]) {
    let url = native::c_string(url.to_vec());
    unsafe { refuse(fetch, &crate::network_error::message(err, &url)) }
}

/// Reject the request's promise with a TypeError of `msg`.
unsafe fn refuse(fetch: &Fetch, msg: &CStr) {
    unsafe {
        __torajs_throw_type_error(msg.as_ptr());
        reject_taken(fetch.promise);
    }
}

/// Reject `promise` with the pending throw.
pub(super) unsafe fn reject_taken(promise: *mut c_void) {
    unsafe {
        let tag = __torajs_throw_take_tag();
        __torajs_promise_reject_taken(promise, tag, __torajs_throw_take());
    }
}
