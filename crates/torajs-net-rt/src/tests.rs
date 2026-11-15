use super::*;
use torajs_syscall::spawn::PollFd;

fn server_feed(parts: &[&[u8]]) -> Vec<Message> {
    let mut inbound = Inbound::new(Side::Server);
    let mut out = Vec::new();
    for part in parts {
        inbound.feed(part, &mut out).unwrap();
    }
    out
}

#[test]
fn pipelined_requests_on_one_connection_come_out_in_order() {
    let bytes = b"GET /a HTTP/1.1\r\nHost: x\r\n\r\nPOST /b HTTP/1.1\r\nContent-Length: 3\r\n\r\nabcGET /c HTTP/1.0\r\n\r\n";
    // the same stream split at every byte
    let mut split: Vec<&[u8]> = Vec::new();
    for i in 0..bytes.len() {
        split.push(&bytes[i..i + 1]);
    }
    for msgs in [server_feed(&[&bytes[..]]), server_feed(&split)] {
        assert_eq!(msgs.len(), 3);
        assert_eq!(
            msgs[0].start,
            [b"GET".to_vec(), b"/a".to_vec(), b"1.1".to_vec()]
        );
        assert!(msgs[0].keep_alive);
        assert_eq!(msgs[0].headers, vec![(b"Host".to_vec(), b"x".to_vec())]);
        assert_eq!(msgs[1].body, b"abc");
        assert_eq!(msgs[2].start[2], b"1.0");
        assert!(!msgs[2].keep_alive);
    }
}

#[test]
fn a_chunked_request_body_is_decoded() {
    let msgs = server_feed(&[
        &b"POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n6\r\nhello \r\n"[..],
        &b"5\r\nworld\r\n0\r\n\r\n"[..],
    ]);
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0].body, b"hello world");
}

#[test]
fn a_framing_error_ends_the_stream() {
    let mut inbound = Inbound::new(Side::Server);
    let mut out = Vec::new();
    assert!(
        inbound
            .feed(b"GET / HTTP/1.1\r\n folded\r\n\r\n", &mut out)
            .is_err()
    );
    inbound.feed(b"GET / HTTP/1.1\r\n\r\n", &mut out).unwrap();
    assert!(out.is_empty());
}

#[test]
fn responses_follow_the_methods_sent() {
    let mut inbound = Inbound::new(Side::Client(Vec::new()));
    inbound.expect_response("HEAD");
    inbound.expect_response("GET");
    let mut out = Vec::new();
    let bytes = b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nHTTP/1.1 201 Created\r\nContent-Length: 2\r\n\r\nok";
    inbound.feed(bytes, &mut out).unwrap();
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].start[0], b"200");
    assert!(out[0].body.is_empty(), "a response to HEAD has no body");
    assert_eq!(
        (out[1].start[1].as_slice(), out[1].body.as_slice()),
        (&b"Created"[..], &b"ok"[..])
    );
    assert_eq!(inbound.end(), End::Clean);
}

#[test]
fn a_body_up_to_the_end_is_whole_at_the_end() {
    let mut inbound = Inbound::new(Side::Client(vec!["GET".into()]));
    let mut out = Vec::new();
    inbound
        .feed(b"HTTP/1.0 200 OK\r\n\r\npart", &mut out)
        .unwrap();
    inbound.feed(b" two", &mut out).unwrap();
    assert!(out.is_empty());
    let End::Last(msg) = inbound.end() else {
        panic!("the body ends with the connection");
    };
    assert_eq!(msg.body, b"part two");
    assert!(!msg.keep_alive);
}

#[test]
fn a_connection_ending_inside_a_body_truncates_it() {
    let mut inbound = Inbound::new(Side::Client(vec!["GET".into()]));
    let mut out = Vec::new();
    inbound
        .feed(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc", &mut out)
        .unwrap();
    assert!(inbound.mid_message());
    assert_eq!(inbound.end(), End::Truncated);
}

#[test]
fn hosts_without_a_lookup() {
    assert_eq!(ipv4(b""), Some([0, 0, 0, 0]));
    assert_eq!(ipv4(b"localhost"), Some([127, 0, 0, 1]));
    assert_eq!(ipv4(b"10.0.0.255"), Some([10, 0, 0, 255]));
    for host in [
        &b"10.0.0.256"[..],
        b"1.2.3",
        b"1.2.3.4.5",
        b"example.com",
        b"1..2.3",
    ] {
        assert_eq!(ipv4(host), None, "{host:?}");
    }
}

#[test]
fn packed_fields_and_spellings() {
    assert_eq!(
        pairs(b"A\0b\0C\0\0"),
        vec![(&b"A"[..], &b"b"[..]), (&b"C"[..], &b""[..])]
    );
    // U+D800 alone in WTF-8, then é
    assert_eq!(
        usv(vec![b'x', 0xED, 0xA0, 0x80, 0xC3, 0xA9]),
        b"x\xEF\xBF\xBD\xC3\xA9"
    );
    assert_eq!(
        latin1_of_wtf8(&[b'a', 0xC3, 0xBF, 0xC2, 0x80]),
        [b'a', 0xFF, 0x80]
    );
}

#[test]
fn a_loopback_server_and_client_exchange_messages() {
    let mut reg = Registry::default();
    let listener = reg.listen([127, 0, 0, 1], 0, 16).unwrap();
    let port = reg.local_port(listener).unwrap();
    assert_ne!(port, 0);
    let client = reg.connect([127, 0, 0, 1], port).unwrap();
    let host: &[u8] = b"127.0.0.1";
    assert!(
        reg.head(client, 0, "POST", "/x", &[(&b"Host"[..], host)], 3.0)
            .is_ok()
    );
    assert!(reg.send(client, b"abc", false, false).is_some());
    let accepted = next_event(&mut reg);
    let registry::Event::Accepted { conn, from } = accepted else {
        panic!("the accept first: {accepted:?}");
    };
    assert_eq!(from, listener);
    let request = next_event(&mut reg);
    assert!(
        matches!(request, registry::Event::Request { conn: c, .. } if c == conn),
        "then its request: {request:?}"
    );
    let registry::Event::Request { conn, from, msg } = request else {
        panic!("a request first: {request:?}");
    };
    assert_eq!(from, listener);
    assert_eq!(
        (msg.start[0].as_slice(), msg.body.as_slice()),
        (&b"POST"[..], &b"abc"[..])
    );
    assert_eq!(reg.head(conn, 200, "OK", "", &[], -1.0), Ok(0));
    assert_eq!(reg.send(conn, b"hi", true, true), Some(0));
    let response = next_event(&mut reg);
    let registry::Event::Response { conn: got, msg } = response else {
        panic!("then its response: {response:?}");
    };
    assert_eq!((got, msg.body.as_slice()), (client, &b"hi"[..]));
    reg.close(client);
    assert_eq!(next_event(&mut reg), registry::Event::Closed { conn });
    // the peer's handle is gone: a late head or send says so
    assert_eq!(
        reg.head(conn, 200, "OK", "", &[], 0.0),
        Err(registry::HeadError::Gone)
    );
    assert_eq!(reg.send(conn, b"late", false, false), None);
    reg.close(listener);
    assert!(reg.is_idle());
}

/// Wait until an event is ready and take it.
fn next_event(reg: &mut Registry) -> registry::Event {
    loop {
        if let Some(event) = reg.ready.pop_front() {
            return event;
        }
        assert!(step(reg));
    }
}

#[test]
fn output_past_the_high_water_mark_reports_its_drain() {
    let mut reg = Registry::default();
    let listener = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
    let port = reg.local_port(listener).unwrap();
    let client = reg.connect([127, 0, 0, 1], port).unwrap();
    assert!(reg.head(client, 0, "GET", "/", &[], -2.0).is_ok());
    let registry::Event::Accepted { conn, .. } = next_event(&mut reg) else {
        panic!("an accept");
    };
    let _request = next_event(&mut reg);
    let big = vec![b'x'; 8 * 1024 * 1024];
    let left = reg
        .head(conn, 200, "OK", "", &[], big.len() as f64)
        .unwrap();
    assert_eq!(left, 0);
    let left = reg.send(conn, &big, false, false).unwrap();
    assert!(
        left >= HIGH_WATER,
        "the socket cannot take 8 MiB at once: {left}"
    );
    // the client reads while it waits for its response, so the server's
    // output drains, and the response is whole after the drain
    let mut drained = false;
    let response = loop {
        match next_event(&mut reg) {
            registry::Event::Drained { id, .. } => {
                assert_eq!(id, conn);
                drained = true;
            }
            event => break event,
        }
    };
    assert!(drained);
    let registry::Event::Response { msg, .. } = response else {
        panic!("the response: {response:?}");
    };
    assert_eq!(msg.body.len(), big.len());
    reg.close(client);
    reg.close(listener);
    while step(&mut reg) {}
    assert!(reg.is_idle());
}

#[test]
fn a_head_http_cannot_carry_is_refused() {
    let mut reg = Registry::default();
    let listener = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
    let field: &[u8] = b"a\nb";
    assert_eq!(
        reg.head(listener, 200, "OK", "", &[(&b"X"[..], field)], 0.0),
        Err(registry::HeadError::Refused)
    );
    reg.close(listener);
    assert!(reg.is_idle());
}

#[test]
fn a_refused_connection_fails_with_its_errno() {
    let mut reg = Registry::default();
    let listener = reg.listen([127, 0, 0, 1], 0, 1).unwrap();
    let port = reg.local_port(listener).unwrap();
    reg.close(listener);
    let refused = match reg.connect([127, 0, 0, 1], port) {
        Err(Errno(e)) => e,
        Ok(id) => loop {
            assert!(step(&mut reg));
            if let Some(registry::Event::Failed { id: got, errno }) = reg.ready.pop_back() {
                assert_eq!(got, id);
                break errno;
            }
        },
    };
    assert_eq!(errno_code(refused), "ECONNREFUSED");
    assert!(reg.is_idle());
}

/// One wait as the host loop makes it: arm, `poll`, dispatch. Answers
/// whether there was anything to wait on.
fn step(reg: &mut Registry) -> bool {
    let mut fds: Vec<PollFd> = Vec::new();
    let _ = reg.arm(true, |fd, events| {
        fds.push(PollFd {
            fd,
            events,
            revents: 0,
        });
        (fds.len() - 1) as u32
    });
    if fds.is_empty() {
        return false;
    }
    torajs_syscall::spawn::poll(&mut fds).unwrap();
    reg.dispatch(|slot| fds[slot as usize].revents);
    true
}

fn armed(reg: &mut Registry, waiting: bool) -> u32 {
    let mut n = 0u32;
    let _ = reg.arm(waiting, |_, _| {
        n += 1;
        n - 1
    });
    n
}

#[test]
fn alive_answers_exactly_when_arm_adds_a_descriptor() {
    let mut reg = Registry::default();
    assert!(!reg.has_wants(true));
    assert_eq!(armed(&mut reg, true), 0);
    let listener = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
    // a listening socket is waited on only while the module waits
    assert!(reg.has_wants(true) && !reg.has_wants(false));
    assert_eq!((armed(&mut reg, true), armed(&mut reg, false)), (1, 0));
    let port = reg.local_port(listener).unwrap();
    let client = reg.connect([127, 0, 0, 1], port).unwrap();
    assert!(reg.head(client, 0, "GET", "/", &[], -2.0).is_ok());
    // written or still queued, the client socket is waited on while
    // the module waits
    assert_eq!(armed(&mut reg, true), 2);
    assert_eq!(reg.has_wants(false), armed(&mut reg, false) > 0);
    reg.close(client);
    reg.close(listener);
    while step(&mut reg) {}
    assert!(reg.is_idle() && !reg.has_wants(true));
}

/// Arm as the host loop does: the descriptors added, their events, and
/// the wait's limit.
fn arm_events(reg: &mut Registry) -> (Vec<i16>, i32) {
    let mut events = Vec::new();
    let limit = reg.arm(true, |_, e| {
        events.push(e);
        (events.len() - 1) as u32
    });
    (events, limit)
}

#[test]
fn a_stalled_listener_rests_through_one_wait_then_reads_again() {
    use torajs_syscall::spawn::POLLIN;
    let mut reg = Registry::default();
    let listener = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
    assert_eq!(arm_events(&mut reg), (vec![POLLIN], -1));
    // an accept that fails during the wait rests the listener through
    // the next one, not just to the end of this dispatch
    reg.stall(listener);
    reg.dispatch(|_| 0);
    assert_eq!(arm_events(&mut reg), (vec![], 100));
    // the rest is over once that wait is
    reg.dispatch(|_| 0);
    assert_eq!(arm_events(&mut reg), (vec![POLLIN], -1));
    // a wait the module does not make does not end the rest
    reg.stall(listener);
    reg.dispatch(|_| 0);
    assert_eq!(reg.arm(false, |_, _| 0), -1);
    reg.dispatch(|_| 0);
    assert_eq!(arm_events(&mut reg), (vec![], 100));
    reg.close(listener);
    assert!(reg.is_idle());
}
