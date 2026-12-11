//! A listener's accepts and a socket's room to write through the
//! completion queue, and what a wait answers meanwhile.

use crate::registry::{self, Registry};
use crate::test_pump::pump;
use crate::tests::{next_event, step};

/// The wait's limit while the module waits.
fn limit(reg: &mut Registry) -> i32 {
    reg.limit(true)
}

#[test]
fn a_stalled_listener_rests_through_one_wait_then_reads_again() {
    let mut reg = Registry::default();
    let listener = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
    assert_eq!(limit(&mut reg), -1);
    // an accept that fails during the wait rests the listener through
    // the next one, not just to the end of this settle
    reg.stall(listener);
    reg.settle();
    assert_eq!(limit(&mut reg), 100);
    // the rest is over once that wait is
    reg.settle();
    assert_eq!(limit(&mut reg), -1);
    // a wait the module does not make does not end the rest
    reg.stall(listener);
    reg.settle();
    assert_eq!(reg.limit(false), -1);
    reg.settle();
    assert_eq!(limit(&mut reg), 100);
    reg.close(listener);
    assert!(reg.is_idle());
}

#[test]
fn a_failed_accept_rests_the_listener_until_the_next_wait_ends() {
    let mut reg = Registry::default();
    let listener = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
    let port = reg.local_port(listener).unwrap();
    // the state a failed accept leaves: the queue paused the accept
    reg.stall(listener);
    let peer = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    // the wait with the listener resting takes no connection
    assert!(step(&mut reg));
    assert!(reg.ready.is_empty(), "{:?}", reg.ready);
    // once it is over, the waiting connection is taken
    assert!(step(&mut reg));
    let accepted = reg.ready.pop_front();
    let Some(registry::Event::Accepted { conn, from }) = accepted else {
        panic!("an accept: {accepted:?}");
    };
    assert_eq!(from, listener);
    drop(peer);
    reg.close(conn);
    reg.close(listener);
    while step(&mut reg) {}
    assert!(reg.is_idle());
}

#[test]
fn a_listener_whose_accept_registration_failed_accepts_after_its_rest() {
    use std::os::fd::IntoRawFd;
    let mut reg = Registry::default();
    let listener = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
    let port = reg.local_port(listener).unwrap();
    // a descriptor number that is not open
    let gone = std::net::UdpSocket::bind("127.0.0.1:0")
        .unwrap()
        .into_raw_fd();
    torajs_syscall::close(gone).unwrap();
    // the kernel refuses the accept: the record ends, not pauses
    reg.accept_refused(listener, gone);
    assert!(pump(&mut reg, true, false, 1000));
    assert!(reg.ready.is_empty(), "{:?}", reg.ready);
    assert_eq!(limit(&mut reg), 100);
    // the rest ends with a wait; then a connection is taken
    assert!(pump(&mut reg, true, false, 1000));
    let peer = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut waits = 0;
    let accepted = loop {
        if let Some(event) = reg.ready.pop_front() {
            break event;
        }
        waits += 1;
        assert!(waits <= 20, "no accept after {waits} waits");
        assert!(pump(&mut reg, true, false, 100));
    };
    let registry::Event::Accepted { conn, from } = accepted else {
        panic!("an accept: {accepted:?}");
    };
    assert_eq!(from, listener);
    drop(peer);
    reg.close(conn);
    reg.close(listener);
    while step(&mut reg) {}
    assert!(reg.is_idle());
}

#[test]
fn a_full_socket_is_written_when_the_queue_reports_room() {
    use std::io::Read;
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let mut reg = Registry::default();
    let client = reg.stream_connect([127, 0, 0, 1], port).unwrap();
    let (mut peer, _) = server.accept().unwrap();
    loop {
        match reg.stream_ready.pop_front() {
            Some(registry::Event::Connected { id }) if id == client => break,
            Some(event) => panic!("the connect: {event:?}"),
            None => assert!(pump(&mut reg, false, true, -1)),
        }
    }
    // more than the socket takes while the peer does not read
    let big = vec![b'x'; 8 * 1024 * 1024];
    let left = reg.send(client, &big, false, false).unwrap();
    assert!(left > 0, "the socket took all {} bytes", big.len());
    // the output left keeps a wait alive with no loop reading
    reg.stream_waiting = false;
    assert!(reg.has_wants(false));
    let reader = std::thread::spawn(move || {
        let (mut n, mut chunk) = (0usize, vec![0u8; 64 * 1024]);
        loop {
            match peer.read(&mut chunk).unwrap() {
                0 => return n,
                k => n += k,
            }
        }
    });
    let taken = loop {
        match reg.stream_ready.pop_front() {
            Some(registry::Event::Drained { id, taken }) if id == client => break taken,
            Some(event) => panic!("the drain: {event:?}"),
            None => assert!(pump(&mut reg, false, true, -1)),
        }
    };
    assert_eq!(taken, big.len() as u64);
    reg.stream_waiting = false;
    assert!(!reg.has_wants(false));
    reg.stream_destroy(client);
    assert_eq!(reader.join().unwrap(), big.len());
    assert!(reg.is_idle());
}

#[test]
fn a_second_request_the_peer_ends_before_answering_fails() {
    use std::io::{Read, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let mut reg = Registry::default();
    let client = reg.connect([127, 0, 0, 1], port).unwrap();
    let (mut peer, _) = server.accept().unwrap();
    // the request is written only as the registry waits
    let read_head = |reg: &mut Registry, peer: &mut std::net::TcpStream| {
        while reg.has_wants(false) {
            assert!(pump(reg, true, false, 10));
        }
        let (mut got, mut chunk) = (Vec::new(), [0u8; 1024]);
        while !got.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = peer.read(&mut chunk).unwrap();
            assert_ne!(n, 0, "the request is whole before the end");
            got.extend_from_slice(&chunk[..n]);
        }
    };
    assert!(reg.head(client, 0, "GET", "/a", &[], -2.0).is_ok());
    read_head(&mut reg, &mut peer);
    peer.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
        .unwrap();
    let response = next_event(&mut reg);
    assert!(
        matches!(response, registry::Event::Response { conn, .. } if conn == client),
        "the first response: {response:?}"
    );
    // a second request on the same connection, which the peer ends
    // without answering: a hang-up, though the first was answered
    assert!(reg.head(client, 0, "GET", "/b", &[], -2.0).is_ok());
    read_head(&mut reg, &mut peer);
    drop(peer);
    assert_eq!(
        next_event(&mut reg),
        registry::Event::Failed {
            id: client,
            errno: 0
        }
    );
    while step(&mut reg) {}
    assert!(reg.is_idle());
}
