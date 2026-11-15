use super::*;
use registry::Event;
use torajs_syscall::spawn::PollFd;

/// One wait as the host loop makes it, with the stream loop waiting.
fn step(reg: &mut Registry) -> bool {
    reg.stream_waiting = true;
    let mut fds: Vec<PollFd> = Vec::new();
    let _ = reg.arm(false, |fd, events| {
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

fn next_event(reg: &mut Registry) -> Event {
    loop {
        if let Some(event) = reg.stream_ready.pop_front() {
            assert!(reg.ready.is_empty(), "stream events stay off the module's");
            return event;
        }
        assert!(step(reg));
    }
}

/// The bytes that reach `id` until `n` have arrived.
fn read_n(reg: &mut Registry, id: u32, n: usize) -> Vec<u8> {
    let mut got = Vec::new();
    while got.len() < n {
        match next_event(reg) {
            Event::Data { id: from, bytes } => {
                assert_eq!(from, id);
                got.extend_from_slice(&bytes);
            }
            event => panic!("data for {id}: {event:?}"),
        }
    }
    got
}

fn pair(reg: &mut Registry) -> (u32, u32, u32) {
    let listener = reg.stream_listen([127, 0, 0, 1], 0, 4).unwrap();
    let port = reg.local_port(listener).unwrap();
    let client = reg.stream_connect([127, 0, 0, 1], port).unwrap();
    let (mut conn, mut up) = (None, false);
    while conn.is_none() || !up {
        match next_event(reg) {
            Event::Accepted { conn: c, from } => {
                assert_eq!(from, listener);
                conn = Some(c);
            }
            Event::Connected { id } => {
                assert_eq!(id, client);
                up = true;
            }
            event => panic!("an accept and a connect: {event:?}"),
        }
    }
    (listener, client, conn.unwrap())
}

#[test]
fn bytes_go_both_ways_uncut() {
    let mut reg = Registry::default();
    let (listener, client, conn) = pair(&mut reg);
    // not HTTP: a stream hands it on as it is
    assert_eq!(reg.send(client, b"GET nothing\r\n", false, false), Some(0));
    assert_eq!(read_n(&mut reg, conn, 13), b"GET nothing\r\n");
    assert_eq!(reg.send(conn, b"pong", false, false), Some(0));
    assert_eq!(read_n(&mut reg, client, 4), b"pong");
    reg.stream_destroy(client);
    reg.stream_destroy(conn);
    reg.close(listener);
    assert!(reg.is_idle());
}

#[test]
fn a_stream_ended_still_reads_until_the_peer_ends() {
    let mut reg = Registry::default();
    let (listener, client, conn) = pair(&mut reg);
    assert!(reg.stream_end(client));
    // the FIN goes at once, as nothing is queued, and is reported first
    assert!(matches!(next_event(&mut reg), Event::Finished { id, .. } if id == client));
    assert!(matches!(next_event(&mut reg), Event::End { id } if id == conn));
    // the peer's side is still open: what it writes arrives
    assert_eq!(reg.send(conn, b"after", false, false), Some(0));
    assert_eq!(read_n(&mut reg, client, 5), b"after");
    // the server closes once both sides have ended
    assert!(reg.stream_end(conn));
    let mut closed = Vec::new();
    while closed.len() < 2 {
        match next_event(&mut reg) {
            Event::End { id } => assert_eq!(id, client),
            Event::Finished { id, .. } => assert_eq!(id, conn),
            Event::Closed { conn } => closed.push(conn),
            event => panic!("ends and closes: {event:?}"),
        }
    }
    closed.sort();
    assert_eq!(closed, [client, conn]);
    reg.close(listener);
    while step(&mut reg) {}
    assert!(reg.is_idle());
}

#[test]
fn a_refused_stream_fails() {
    let mut reg = Registry::default();
    let listener = reg.stream_listen([127, 0, 0, 1], 0, 1).unwrap();
    let port = reg.local_port(listener).unwrap();
    reg.close(listener);
    let refused = match reg.stream_connect([127, 0, 0, 1], port) {
        Err(Errno(e)) => e,
        Ok(id) => match next_event(&mut reg) {
            Event::Failed { id: got, errno } => {
                assert_eq!(got, id);
                errno
            }
            event => panic!("a failure: {event:?}"),
        },
    };
    assert_eq!(errno_code(refused), "ECONNREFUSED");
    assert!(reg.is_idle());
}

#[test]
fn a_stream_reports_its_fin_before_its_close() {
    let mut reg = Registry::default();
    let (listener, client, conn) = pair(&mut reg);
    assert!(reg.stream_end(client));
    let mut ended = false;
    while !ended {
        match next_event(&mut reg) {
            Event::Finished { id, .. } if id == client => {}
            Event::End { id } if id == conn => ended = true,
            event => panic!("the client's fin, then the server's end: {event:?}"),
        }
    }
    // the peer ended first: ending now sends the FIN, then both are done
    assert!(reg.stream_end(conn));
    assert_eq!(
        reg.stream_ready.pop_front(),
        Some(Event::Finished { id: conn, taken: 0 })
    );
    assert_eq!(reg.stream_ready.pop_front(), Some(Event::Closed { conn }));
    reg.stream_destroy(client);
    reg.close(listener);
    while step(&mut reg) {}
    assert!(reg.is_idle());
}

#[test]
fn a_write_to_a_gone_peer_fails_on_a_half_open_stream() {
    let mut reg = Registry::default();
    let (listener, client, conn) = pair(&mut reg);
    reg.stream_destroy(conn);
    // the peer's FIN comes once; a hang-up seen again adds no second end
    assert!(matches!(next_event(&mut reg), Event::End { id } if id == client));
    // the client still writes: the peer answers with a reset, after
    // which a write fails and says so although nothing reads
    let start = std::time::Instant::now();
    let errno = loop {
        assert!(start.elapsed().as_secs() < 10, "no write failed");
        if reg
            .send(client, b"after the peer went", false, false)
            .is_none()
        {
            match reg.stream_ready.pop_front() {
                Some(Event::WriteFailed { id, errno }) if id == client => break errno,
                event => panic!("a failed write: {event:?}"),
            }
        }
        assert_eq!(reg.stream_ready.pop_front(), None, "no second end");
        std::thread::sleep(std::time::Duration::from_millis(1));
    };
    assert!(
        matches!(errno_code(errno), "EPIPE" | "ECONNRESET"),
        "{errno}"
    );
    reg.close(listener);
    while step(&mut reg) {}
    assert!(reg.is_idle());
}

#[test]
fn a_write_the_socket_did_not_take_at_once_reports_its_drain() {
    let mut reg = Registry::default();
    let (listener, client, conn) = pair(&mut reg);
    let big = vec![b'x'; 8 * 1024 * 1024];
    let left = reg.send(client, &big, false, false).unwrap();
    assert!(left > 0, "8 MiB do not fit a loopback socket's buffers");
    let (mut got, mut drained) = (0, false);
    while got < big.len() || !drained {
        match next_event(&mut reg) {
            Event::Data { id, bytes } if id == conn => got += bytes.len(),
            Event::Drained { id, taken } if id == client => {
                assert_eq!(taken, big.len() as u64, "all of it is with the kernel");
                drained = true;
            }
            event => panic!("data and a drain: {event:?}"),
        }
    }
    reg.stream_destroy(client);
    reg.stream_destroy(conn);
    reg.close(listener);
    assert!(reg.is_idle());
}
