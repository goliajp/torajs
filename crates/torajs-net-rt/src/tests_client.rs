//! The runtime's own requests: their outcomes go to their sinks, never
//! to the module's events.

use std::cell::RefCell;
use std::rc::Rc;

use torajs_syscall::spawn::PollFd;
use torajs_syscall::{monotonic_hz, monotonic_ticks};

use crate::registry::client::{Arrival, BodyOutcome, Failure, Outcome, Request};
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
        head_first: false,
    }
}

/// Run waits until a completion is queued, and hand it to its sink.
fn complete(reg: &mut Registry, waiting: bool) {
    loop {
        if let Some(job) = reg.completed() {
            return job.run();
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
    let Some(Ok(Arrival::Whole(msg))) = got.borrow_mut().take() else {
        panic!("a whole response");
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

/// A listener, a head-first GET to it, and the accepted connection the
/// module serves it on.
fn served(reg: &mut Registry, got: &Got) -> (u32, u32) {
    let listener = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
    let port = reg.local_port(listener).unwrap();
    let mut req = get(port, far());
    req.head_first = true;
    let id = reg.request(req, sink(got));
    let conn = loop {
        match reg.ready.pop_front() {
            Some(Event::Request { conn, .. }) => break conn,
            Some(_) => {}
            None => assert!(step(reg, true)),
        }
    };
    (id, conn)
}

type GotBody = Rc<RefCell<Option<BodyOutcome>>>;

fn body_sink(got: &GotBody) -> crate::BodySink {
    let got = got.clone();
    Box::new(move |o| *got.borrow_mut() = Some(o))
}

#[test]
fn a_head_first_request_gets_the_head_then_the_body() {
    let mut reg = Registry::default();
    let got: Got = Rc::default();
    let (id, conn) = served(&mut reg, &got);
    assert_eq!(reg.head(conn, 200, "OK", "", &[], 4.0), Ok(0));
    assert_eq!(reg.send(conn, b"ab", false, false), Some(0));
    complete(&mut reg, false);
    let Some(Ok(Arrival::Head(msg))) = got.borrow_mut().take() else {
        panic!("the head alone");
    };
    assert_eq!(msg.start[0], b"200");
    assert!(msg.body.is_empty());
    let body: GotBody = Rc::default();
    assert!(reg.attach_body(id, body_sink(&body)).is_none());
    assert!(reg.has_wants(false), "the body keeps the request alive");
    assert_eq!(reg.send(conn, b"cd", false, false), Some(0));
    complete(&mut reg, false);
    assert_eq!(*body.borrow(), Some(Ok(b"abcd".to_vec())));
}

#[test]
fn a_body_aborted_midway_closes_and_its_sink_comes_back_uncalled() {
    let mut reg = Registry::default();
    let got: Got = Rc::default();
    let (id, conn) = served(&mut reg, &got);
    assert_eq!(reg.head(conn, 200, "OK", "", &[], 4.0), Ok(0));
    assert_eq!(reg.send(conn, b"ab", false, false), Some(0));
    complete(&mut reg, false);
    let body: GotBody = Rc::default();
    assert!(reg.attach_body(id, body_sink(&body)).is_none());
    assert!(reg.abort(id).is_some());
    assert!(reg.abort(id).is_none());
    assert!(body.borrow().is_none());
    // the module's side of the connection sees its peer go
    while reg.ready.is_empty() {
        assert!(step(&mut reg, true));
    }
    assert!(matches!(reg.ready.pop_front(), Some(Event::Closed { .. })));
}

#[test]
fn a_body_the_peer_cuts_fails_after_the_head() {
    let mut reg = Registry::default();
    let got: Got = Rc::default();
    let (id, conn) = served(&mut reg, &got);
    assert_eq!(reg.head(conn, 200, "OK", "", &[], 4.0), Ok(0));
    assert_eq!(reg.send(conn, b"ab", false, false), Some(0));
    complete(&mut reg, false);
    assert!(matches!(*got.borrow(), Some(Ok(Arrival::Head(_)))));
    reg.close(conn);
    let body: GotBody = Rc::default();
    assert!(reg.attach_body(id, body_sink(&body)).is_none());
    complete(&mut reg, false);
    assert_eq!(*body.borrow(), Some(Err(Failure::Io(0))));
}

#[test]
fn a_body_that_ends_with_its_head_waits_for_its_sink() {
    use std::io::{Read, Write};
    use std::sync::mpsc;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (got_req, req_in) = mpsc::channel();
    let (go, answer) = mpsc::channel::<()>();
    let peer = std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut seen = Vec::new();
        let mut buf = [0u8; 256];
        while !seen.ends_with(b"\r\n\r\n") {
            let n = s.read(&mut buf).unwrap();
            seen.extend_from_slice(&buf[..n]);
        }
        got_req.send(()).unwrap();
        answer.recv().unwrap();
        // no length and not chunked: the body ends with the connection
        s.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nhello")
            .unwrap();
        s.shutdown(std::net::Shutdown::Write).unwrap();
        s
    });
    let mut reg = Registry::default();
    let got: Got = Rc::default();
    let mut req = get(port, far());
    req.head_first = true;
    let id = reg.request(req, sink(&got));
    // send the request, never reading while the answer is not all there
    while req_in.try_recv().is_err() {
        let mut fds: Vec<PollFd> = Vec::new();
        reg.arm(false, |fd, events| {
            fds.push(PollFd {
                fd,
                events,
                revents: 0,
            });
            (fds.len() - 1) as u32
        });
        torajs_syscall::spawn::poll_for(&mut fds, 10).unwrap();
        reg.dispatch(|slot| fds[slot as usize].revents);
    }
    go.send(()).unwrap();
    let _stream = peer.join().unwrap();
    // the head, the body and the end come in one read
    complete(&mut reg, false);
    let Some(Ok(Arrival::Head(msg))) = got.borrow_mut().take() else {
        panic!("the head alone");
    };
    assert!(msg.body.is_empty());
    assert!(!reg.has_wants(false), "an ended body waits on nothing");
    let body: GotBody = Rc::default();
    assert!(reg.attach_body(id, body_sink(&body)).is_none());
    reg.completed().expect("queued as the sink arrives").run();
    assert_eq!(*body.borrow(), Some(Ok(b"hello".to_vec())));
    assert!(reg.abort(id).is_none(), "settled already");
}
