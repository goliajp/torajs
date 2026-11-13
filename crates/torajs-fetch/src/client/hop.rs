//! One hop of a request: sending it, and what its outcome makes of the
//! request: the next hop of a redirect, the response, or a failure.

use core::ffi::c_void;
use std::ffi::{CStr, CString};

use torajs_net_rt::{Failure, Message, Outcome, Request};
use torajs_syscall::{HttpError, HttpResponse};

use super::url::Resolved;
use super::{
    __torajs_promise_reject_taken, __torajs_promise_resolve, __torajs_str_alloc,
    __torajs_throw_take, __torajs_throw_take_tag, __torajs_throw_type_error,
};
use super::{CONNECT_MS, Fetch, MAX_REDIRECTS, Settle, inflight};
use crate::{cell, exchange, native};

/// Send this hop of `fetch`.
pub(super) fn send(fetch: Box<Fetch>, bytes: Vec<u8>) {
    let key = fetch.promise as usize;
    let method = fetch.method.clone();
    let req = Request {
        addr: fetch.target.addr,
        port: fetch.target.port,
        method: &method,
        bytes,
        by: fetch.by,
        connect_ms: CONNECT_MS,
    };
    // the sink holds the request: an abort drops it with the sink
    let sink = Box::new(move |o: Outcome| unsafe { arrived(fetch, o) });
    let id = unsafe { torajs_net_rt::request(req, sink) };
    if let Some(e) = inflight().iter_mut().find(|e| e.0 == key) {
        e.1 = id;
    }
}

/// Cancel the request `promise` identifies: its socket closes and the
/// promise stays as it is. False when it settled already.
pub(crate) fn abort(promise: *mut c_void) -> bool {
    let key = promise as usize;
    let Some(&(_, id)) = inflight().iter().find(|e| e.0 == key) else {
        return false;
    };
    // the sink drops the request, which lets go of the promise
    torajs_net_rt::abort(id).is_some()
}

/// A hop's outcome: a redirect to follow, the response, or a failure.
///
/// # Safety
/// Runs from the net source's ready job.
unsafe fn arrived(mut fetch: Box<Fetch>, outcome: Outcome) {
    let msg = match outcome {
        Ok(msg) => msg,
        Err(f) => {
            let err = match f {
                Failure::Connect(_) => HttpError::ConnectFailed,
                _ => HttpError::Transport,
            };
            return unsafe { reject(&fetch, err, &fetch.target.url()) };
        }
    };
    let status = status_of(&msg);
    let location = (matches!(status, 301 | 302 | 303 | 307 | 308))
        .then(|| field(&msg, b"location"))
        .flatten();
    let Some(location) = location else {
        let resp = response(&fetch, msg, status);
        return unsafe { fulfil(&fetch, &resp) };
    };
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
        fetch.fields.retain(|f| !f.0.starts_with("content-"));
    }
    match fetch.target.resolve(&location) {
        Resolved::Covered(next) => {
            // step 13: credentials stay with their origin
            if next.addr != fetch.target.addr || next.port != fetch.target.port {
                fetch.fields.retain(|f| f.0 != "authorization");
            }
            fetch.target = next;
            match fetch.bytes() {
                Some(bytes) => send(fetch, bytes),
                None => unsafe { reject(&fetch, HttpError::Transport, &fetch.target.url()) },
            }
        }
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
            unsafe { fulfil(fetch, &resp) }
        }
        Err(err) => unsafe { reject(fetch, err, url.as_bytes()) },
    }
}

/// The status of a response's start line (three digits).
fn status_of(msg: &Message) -> i64 {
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
fn response(fetch: &Fetch, msg: Message, status: i64) -> HttpResponse {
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

/// Fulfil the request's promise with `resp`.
unsafe fn fulfil(fetch: &Fetch, resp: &HttpResponse) {
    let value = match fetch.settle {
        Settle::Exchange => {
            let out = exchange::encode(resp);
            // past the longest Str, a RangeError
            unsafe { __torajs_str_alloc(out.as_ptr(), out.len() as i64) as i64 }
        }
        Settle::Cell => unsafe { cell::made(resp) as i64 },
    };
    unsafe { __torajs_promise_resolve(fetch.promise, value) };
}

/// Reject the request's promise with the TypeError of `err` for `url`.
unsafe fn reject(fetch: &Fetch, err: HttpError, url: &[u8]) {
    let url = native::c_string(url.to_vec());
    unsafe {
        __torajs_throw_type_error(crate::network_error::message(err, &url).as_ptr());
        let tag = __torajs_throw_take_tag();
        __torajs_promise_reject_taken(fetch.promise, tag, __torajs_throw_take());
    }
}
