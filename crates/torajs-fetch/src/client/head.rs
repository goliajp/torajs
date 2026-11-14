//! The hops of a request the program may abort
//! ([`super::start_abortable`]): each asks for its response's head
//! first, the request settles on the head, and the body goes on to the
//! body promise as it comes. Only the abortable kernel reaches here, so
//! a program whose `fetch` takes no signal links none of it.

use torajs_net_rt::{Arrival, BodyOutcome, Message, Outcome};
use torajs_syscall::HttpError;

use super::hop::{
    failed, follow, fulfil, location_of, reject_taken, response, send_to, status_of, str_of,
};
use super::{__torajs_promise_resolve, __torajs_throw_type_error, Fetch, hop_of};
use crate::native;

/// Send this hop of the abortable `fetch`.
pub(super) fn send(fetch: Box<Fetch>, bytes: Vec<u8>) {
    send_to(fetch, bytes, arrived);
}

/// Close the connection of `fetch`'s current hop, whose head went on
/// and whose body nothing will read.
fn cut(fetch: &Fetch) {
    let id = hop_of(fetch.promise as usize).unwrap_or(u32::MAX);
    drop(torajs_net_rt::abort(id));
}

/// A hop's outcome: a redirect to follow, the response's head (or the
/// whole response), or a failure.
///
/// # Safety
/// Runs from the net source's ready job.
unsafe fn arrived(fetch: Box<Fetch>, outcome: Outcome) {
    let (msg, whole) = match outcome {
        Ok(Arrival::Whole(msg)) => (msg, true),
        Ok(Arrival::Head(msg)) => (msg, false),
        Err(f) => return unsafe { failed(&fetch, f) },
    };
    let status = status_of(&msg);
    let Some(location) = location_of(&msg, status) else {
        return unsafe { settle_head(fetch, msg, status, whole) };
    };
    if !whole {
        // the redirect's body is not read: its connection goes
        cut(&fetch);
    }
    unsafe { follow(fetch, status, location, send) }
}

/// Fulfil the request with the response `msg` without its body, then
/// hand the body on: at once when it came `whole` with the head, else
/// through a body sink on the open connection.
///
/// # Safety
/// Runs from the net source's ready job.
unsafe fn settle_head(fetch: Box<Fetch>, mut msg: Message, status: i64, whole: bool) {
    let body = core::mem::take(&mut msg.body);
    let resp = response(&fetch, msg, status);
    if !unsafe { fulfil(&fetch, &resp) } {
        // no response holds the body: its connection goes
        if !whole {
            cut(&fetch);
        }
        return;
    }
    if whole {
        return unsafe { body_arrived(fetch, Ok(body)) };
    }
    let id = hop_of(fetch.promise as usize).unwrap_or(u32::MAX);
    let sink = Box::new(move |o: BodyOutcome| unsafe { body_arrived(fetch, o) });
    // the sink never runs inside attach_body(); one that comes back
    // drops the request
    drop(torajs_net_rt::attach_body(id, sink));
}

/// The body of an abortable request: its promise settles with the text
/// (decoded as UTF-8 with replacement), or rejects with the TypeError
/// of the failure that cut it.
///
/// # Safety
/// Runs from the net source's ready job, or from [`settle_head`].
unsafe fn body_arrived(fetch: Box<Fetch>, outcome: BodyOutcome) {
    let body = match outcome {
        Ok(bytes) => bytes,
        Err(_) => {
            let url = native::c_string(fetch.target.url());
            let msg = crate::network_error::message(HttpError::Transport, &url);
            unsafe { __torajs_throw_type_error(msg.as_ptr()) };
            return unsafe { reject_taken(fetch.body_promise) };
        }
    };
    let text = String::from_utf8_lossy(&body);
    match unsafe { str_of(text.as_bytes()) } {
        Some(s) => unsafe { __torajs_promise_resolve(fetch.body_promise, s as i64) },
        None => unsafe { reject_taken(fetch.body_promise) },
    }
}
