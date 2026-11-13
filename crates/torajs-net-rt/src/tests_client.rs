//! The runtime's own requests: their outcomes go to their sinks, never
//! to the module's events.

use std::cell::RefCell;
use std::rc::Rc;

use torajs_syscall::spawn::PollFd;
use torajs_syscall::{monotonic_hz, monotonic_ticks};

use crate::registry::client::{Failure, Outcome, Request};
use crate::registry::{Event, Registry};

/// One wait as the host loop makes it, the module waiting or not.
fn step(reg: &mut Registry, waiting: bool) -> bool {
    let mut fds: Vec<PollFd> = Vec::new();
    let limit = reg.arm(waiting, |fd, events| {
        fds.push(PollFd {
            fd,
            events,
            revents: 0,
        });
        (fds.len() - 1) as u32
    });
    if fds.is_empty() && limit < 0 {
        return false;
    }
    torajs_syscall::spawn::poll_for(&mut fds, limit).unwrap();
    reg.dispatch(|slot| fds[slot as usize].revents);
    true
}

fn far() -> u64 {
    monotonic_ticks() + 30 * monotonic_hz()
}

type Got = Rc<RefCell<Option<Outcome>>>;

fn sink(got: &Got) -> crate::Sink {
    let got = got.clone();
    Box::new(move |o| *got.borrow_mut() = Some(o))
}

fn get(port: u16, by: u64) -> Request<'static> {
    Request {
        addr: [127, 0, 0, 1],
        port,
        method: "GET",
        bytes: b"GET /x HTTP/1.1\r\nHost: h\r\n\r\n".to_vec(),
        by,
        connect_ms: 10_000,
    }
}

/// Run waits until a completion is queued, and hand it to its sink.
fn complete(reg: &mut Registry, waiting: bool) {
    loop {
        if let Some((sink, outcome)) = reg.completed() {
            return sink(outcome);
        }
        assert!(step(reg, waiting));
    }
}

#[test]
fn a_response_goes_to_the_sink_and_not_to_the_events() {
    let mut reg = Registry::default();
    let listener = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
    let port = reg.local_port(listener).unwrap();
    let got: Got = Rc::default();
    let id = reg.request(get(port, far()), sink(&got));
    // serve it as the module would, then let the client read with the
    // module no longer waiting
    let conn = loop {
        match reg.ready.pop_front() {
            Some(Event::Request { conn, .. }) => break conn,
            Some(_) => {}
            None => assert!(step(&mut reg, true)),
        }
    };
    assert_eq!(reg.head(conn, 200, "OK", "", &[], 2.0), Ok(0));
    assert_eq!(reg.send(conn, b"hi", false, false), Some(0));
    complete(&mut reg, false);
    let Some(Ok(msg)) = got.borrow_mut().take() else {
        panic!("a response");
    };
    assert_eq!(
        (msg.start[0].as_slice(), msg.body.as_slice()),
        (&b"200"[..], &b"hi"[..])
    );
    assert!(
        reg.ready
            .iter()
            .all(|e| !matches!(e, Event::Response { .. }))
    );
    assert!(reg.abort(id).is_none(), "settled already");
}

#[test]
fn an_aborted_request_closes_and_its_sink_comes_back_uncalled() {
    let mut reg = Registry::default();
    let listener = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
    let port = reg.local_port(listener).unwrap();
    let got: Got = Rc::default();
    let id = reg.request(get(port, far()), sink(&got));
    assert!(reg.has_wants(false), "a pending request is alive");
    assert!(reg.abort(id).is_some());
    assert!(!reg.has_wants(false));
    assert!(reg.abort(id).is_none());
    assert!(got.borrow().is_none());
    reg.close(listener);
    assert!(reg.is_idle());
}

#[test]
fn a_request_nothing_answers_fails_at_its_limit() {
    let mut reg = Registry::default();
    let listener = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
    let port = reg.local_port(listener).unwrap();
    let got: Got = Rc::default();
    let by = monotonic_ticks() + monotonic_hz() / 20;
    reg.request(get(port, by), sink(&got));
    complete(&mut reg, false);
    assert_eq!(*got.borrow(), Some(Err(Failure::Timeout)));
}

#[test]
fn a_refused_request_fails_to_connect() {
    let mut reg = Registry::default();
    // a port bound and closed again: nothing listens on it
    let listener = reg.listen([127, 0, 0, 1], 0, 1).unwrap();
    let port = reg.local_port(listener).unwrap();
    reg.close(listener);
    let got: Got = Rc::default();
    reg.request(get(port, far()), sink(&got));
    complete(&mut reg, false);
    assert!(matches!(*got.borrow(), Some(Err(Failure::Connect(_)))));
    assert!(reg.ready.is_empty());
}
