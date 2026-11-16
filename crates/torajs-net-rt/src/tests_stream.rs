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

/// Close `fd` with `SO_LINGER` 0: the kernel drops the connection and
/// answers the peer with a reset instead of a FIN.
fn close_with_reset(fd: i32) {
    #[cfg(target_os = "macos")]
    let (sol_socket, so_linger) = (0xffff, 0x80);
    #[cfg(target_os = "linux")]
    let (sol_socket, so_linger) = (1, 13);
    // struct linger { l_onoff: 1, l_linger: 0 }
    let linger = [1i32, 0];
    let set = unsafe {
        torajs_syscall::syscall6(
            torajs_syscall::sysno::SYS_SETSOCKOPT,
            fd as i64,
            sol_socket,
            so_linger,
            linger.as_ptr() as i64,
            size_of_val(&linger) as i64,
            0,
        )
    };
    assert_eq!(set, 0);
    torajs_syscall::close(fd).unwrap();
}

#[test]
fn ending_a_stream_the_peer_reset_still_finishes() {
    use torajs_syscall::net;
    let mut reg = Registry::default();
    let lfd = net::socket_tcp_v4().unwrap();
    net::bind_v4(lfd, [127, 0, 0, 1], 0).unwrap();
    net::listen(lfd, 1).unwrap();
    let port = net::getsockname_port(lfd).unwrap();
    let client = reg.stream_connect([127, 0, 0, 1], port).unwrap();
    assert!(matches!(next_event(&mut reg), Event::Connected { id } if id == client));
    let start = std::time::Instant::now();
    let peer = loop {
        assert!(start.elapsed().as_secs() < 10, "no connection to accept");
        if let Some(fd) = net::accept_nonblock(lfd).unwrap() {
            break fd;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    };
    close_with_reset(peer);
    torajs_syscall::close(lfd).unwrap();
    // let the reset arrive before the FIN is asked for, so the
    // shutdown meets a connection that is already gone
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(reg.stream_end(client));
    // the failed shutdown is not reported: the end completes, and the
    // reset reaches the program through the read that follows
    assert_eq!(
        reg.stream_ready.pop_front(),
        Some(Event::Finished {
            id: client,
            taken: 0
        })
    );
    let start = std::time::Instant::now();
    while !reg.is_idle() {
        assert!(start.elapsed().as_secs() < 10, "the stream never closed");
        match reg.stream_ready.pop_front() {
            Some(Event::Failed { id, errno }) => {
                assert_eq!(id, client);
                assert_eq!(errno_code(errno), "ECONNRESET");
            }
            Some(Event::End { id } | Event::Closed { conn: id }) => assert_eq!(id, client),
            Some(event) => panic!("a reset or an end: {event:?}"),
            None => assert!(step(&mut reg)),
        }
    }
}

#[test]
fn a_write_taken_at_once_may_follow_a_drain_measured_before_it() {
    let mut reg = Registry::default();
    let (listener, client, conn) = pair(&mut reg);
    let big = vec![b'x'; 8 * 1024 * 1024];
    assert!(reg.send(client, &big, false, false).unwrap() > 0);
    // the peer reads until the rest is out; the events stay queued, as
    // the program has not taken them yet
    let start = std::time::Instant::now();
    let drained = |reg: &Registry| {
        reg.stream_ready.iter().find_map(|e| match e {
            Event::Drained { id, taken } if *id == client => Some(*taken),
            _ => None,
        })
    };
    while drained(&reg).is_none() {
        assert!(start.elapsed().as_secs() < 10, "no drain");
        assert!(step(&mut reg));
    }
    // the socket takes the next write at once, yet the drain still on
    // its way counts only the bytes written before it
    assert_eq!(reg.send(client, b"x", false, false), Some(0));
    let total = big.len() as u64 + 1;
    let taken = drained(&reg).unwrap();
    assert_eq!(taken, big.len() as u64);
    assert!(taken < total);
    reg.stream_destroy(client);
    reg.stream_destroy(conn);
    reg.close(listener);
    assert!(reg.is_idle());
}
