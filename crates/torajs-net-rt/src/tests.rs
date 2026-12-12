use super::*;
use crate::registry::Registry;
use crate::test_pump::pump;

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
pub(crate) fn next_event(reg: &mut Registry) -> registry::Event {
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

#[test]
fn errno_code_names_address_not_available() {
    assert_eq!(
        errno_code(torajs_syscall::net::EADDRNOTAVAIL),
        "EADDRNOTAVAIL"
    );
    assert_eq!(errno_code(9999), "UNKNOWN");
}

#[test]
fn errno_code_names_the_other_connection_errors() {
    use torajs_syscall::net::{
        ECONNABORTED, EHOSTUNREACH, ENETDOWN, ENETUNREACH, ENOTCONN, EPROTO, ETIMEDOUT,
    };
    let named = [
        (ECONNABORTED, "ECONNABORTED"),
        (EHOSTUNREACH, "EHOSTUNREACH"),
        (ENETDOWN, "ENETDOWN"),
        (ENETUNREACH, "ENETUNREACH"),
        (ENOTCONN, "ENOTCONN"),
        (EPROTO, "EPROTO"),
        (ETIMEDOUT, "ETIMEDOUT"),
    ];
    for (errno, name) in named {
        assert_eq!(errno_code(errno), name);
    }
    // the numbers against a second source: the kind std gives each
    #[cfg(unix)]
    {
        use std::io::{Error, ErrorKind};
        let kinds = [
            (ECONNABORTED, ErrorKind::ConnectionAborted),
            (EHOSTUNREACH, ErrorKind::HostUnreachable),
            (ENETDOWN, ErrorKind::NetworkDown),
            (ENETUNREACH, ErrorKind::NetworkUnreachable),
            (ENOTCONN, ErrorKind::NotConnected),
            (ETIMEDOUT, ErrorKind::TimedOut),
        ];
        for (errno, kind) in kinds {
            assert_eq!(Error::from_raw_os_error(errno).kind(), kind);
        }
    }
}

/// One wait with the module's loop waiting. Answers whether there was
/// anything to wait on.
pub(crate) fn step(reg: &mut Registry) -> bool {
    pump(reg, true, false, -1)
}

#[test]
fn alive_answers_exactly_when_a_wait_has_something_to_do() {
    let mut reg = Registry::default();
    assert!(!reg.has_wants(true) && !reg.has_wants(false));
    let listener = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
    // a listening socket is waited on only while the module waits
    assert!(reg.has_wants(true) && !reg.has_wants(false));
    let port = reg.local_port(listener).unwrap();
    let client = reg.connect([127, 0, 0, 1], port).unwrap();
    let registry::Event::Accepted { conn, .. } = next_event(&mut reg) else {
        panic!("an accept");
    };
    // more than the socket takes at once: output left to write
    let big = vec![b'x'; 8 * 1024 * 1024];
    assert!(
        reg.head(client, 0, "POST", "/", &[], big.len() as f64)
            .is_ok()
    );
    assert!(reg.send(client, &big, false, false).unwrap() > 0);
    // a client with output left is waited on whether or not the module waits
    assert!(reg.has_wants(true) && reg.has_wants(false));
    reg.close(conn);
    reg.close(client);
    reg.close(listener);
    while step(&mut reg) {}
    assert!(reg.is_idle() && !reg.has_wants(true) && !reg.has_wants(false));
}

/// How many descriptors the completion queue waits on in one wait.
#[cfg(all(target_os = "macos", not(torajs_ioq_poll)))]
fn descriptors(reg: &mut Registry) -> u32 {
    let _ = reg.limit(true);
    let q = unsafe { crate::host_source::__torajs_loop_io() }.cast::<torajs_ioq::Ioq>();
    let mut n = 0u32;
    unsafe {
        (*q).submit().unwrap();
        (*q).poll_fds(|_, _| n += 1);
    }
    n
}

/// Wait until no socket has output left or a handshake to end.
#[cfg(all(target_os = "macos", not(torajs_ioq_poll)))]
fn settle(reg: &mut Registry) {
    while reg.has_wants(false) {
        assert!(pump(reg, true, false, 10));
    }
}

/// Only the kqueue backend keeps a connection's read out of the
/// descriptors: the poll backend waits on one per registered read.
#[cfg(all(target_os = "macos", not(torajs_ioq_poll)))]
#[test]
fn an_idle_connection_adds_no_descriptor_to_the_wait() {
    let mut reg = Registry::default();
    let listener = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
    let port = reg.local_port(listener).unwrap();
    let first = reg.connect([127, 0, 0, 1], port).unwrap();
    let registry::Event::Accepted { conn: a, .. } = next_event(&mut reg) else {
        panic!("an accept");
    };
    settle(&mut reg);
    let before = descriptors(&mut reg);
    let second = reg.connect([127, 0, 0, 1], port).unwrap();
    let registry::Event::Accepted { conn: b, .. } = next_event(&mut reg) else {
        panic!("an accept");
    };
    settle(&mut reg);
    assert_eq!(descriptors(&mut reg), before);
    for id in [first, a, second, b, listener] {
        reg.close(id);
    }
    while step(&mut reg) {}
    assert!(reg.is_idle());
}

#[test]
fn a_response_then_the_peers_end_in_a_later_wait_closes_quietly() {
    use std::io::{Read, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let mut reg = Registry::default();
    let client = reg.connect([127, 0, 0, 1], port).unwrap();
    assert!(reg.head(client, 0, "GET", "/", &[], -2.0).is_ok());
    // connected and the request written
    while reg.has_wants(false) {
        assert!(pump(&mut reg, true, false, 10));
    }
    let (mut peer, _) = server.accept().unwrap();
    let mut got = Vec::new();
    let mut chunk = [0u8; 1024];
    while !got.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = peer.read(&mut chunk).unwrap();
        assert_ne!(n, 0, "the request is whole before the end");
        got.extend_from_slice(&chunk[..n]);
    }
    peer.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
        .unwrap();
    let response = next_event(&mut reg);
    let registry::Event::Response { conn, msg } = response else {
        panic!("the response: {response:?}");
    };
    assert_eq!((conn, msg.body.as_slice()), (client, &b"ok"[..]));
    // the program keeps the connection; the peer ends it later
    drop(peer);
    let mut seen = Vec::new();
    for _ in 0..50 {
        let more = pump(&mut reg, true, false, 20);
        seen.extend(reg.ready.drain(..));
        if !more {
            break;
        }
    }
    assert!(seen.is_empty(), "no event after the response: {seen:?}");
    assert!(reg.is_idle());
}
