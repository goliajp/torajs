use super::*;
use crate::spawn::{POLLIN, POLLOUT, PollFd, poll};

const LOOPBACK: [u8; 4] = [127, 0, 0, 1];

fn wait_for(fd: i32, events: i16) -> i16 {
    let mut fds = [PollFd {
        fd,
        events,
        revents: 0,
    }];
    assert_eq!(poll(&mut fds).unwrap(), 1);
    fds[0].revents
}

fn listener() -> (i32, u16) {
    let fd = socket_tcp_v4().unwrap();
    set_reuseaddr(fd).unwrap();
    bind_v4(fd, LOOPBACK, 0).unwrap();
    listen(fd, 16).unwrap();
    let port = getsockname_port(fd).unwrap();
    assert_ne!(port, 0);
    (fd, port)
}

fn read_some(fd: i32) -> Vec<u8> {
    wait_for(fd, POLLIN);
    let mut buf = [0u8; 64];
    let n = unsafe { crate::read(fd, &mut buf) }.unwrap();
    buf[..n].to_vec()
}

#[test]
fn a_loopback_connection_carries_bytes_both_ways() {
    let (lfd, port) = listener();
    assert_eq!(accept_nonblock(lfd).unwrap(), None);

    let client = socket_tcp_v4().unwrap();
    if connect_nonblock(client, LOOPBACK, port).unwrap() == Connect::InProgress {
        assert_ne!(wait_for(client, POLLOUT) & POLLOUT, 0);
        connect_result(client).unwrap();
    }
    wait_for(lfd, POLLIN);
    let server = accept_nonblock(lfd).unwrap().expect("a pending connection");

    // the accepted socket is non-blocking too
    let mut buf = [0u8; 8];
    let empty = unsafe { crate::read(server, &mut buf) }.unwrap_err();
    assert_eq!(empty.0, crate::spawn::EAGAIN);

    assert_eq!(send(client, b"ping").unwrap(), 4);
    assert_eq!(read_some(server), b"ping");
    assert_eq!(send(server, b"pong!").unwrap(), 5);
    assert_eq!(read_some(client), b"pong!");

    // each end names the other: the server's peer is the client's local end
    let (local, local_port) = address_v4(client, Name::Local).unwrap();
    assert_eq!(
        (local, address_v4(client, Name::Peer).unwrap()),
        (LOOPBACK, (LOOPBACK, port))
    );
    assert_eq!(address_v4(server, Name::Peer).unwrap(), (local, local_port));
    assert_eq!(address_v4(server, Name::Local).unwrap(), (LOOPBACK, port));
    assert!(
        address_v4(lfd, Name::Peer).is_err(),
        "a listener has no peer"
    );

    shutdown(client, Shutdown::Write).unwrap();
    assert_eq!(read_some(server), b"");

    crate::close(client).unwrap();
    crate::close(server).unwrap();
    crate::close(lfd).unwrap();
}

#[test]
fn a_write_to_a_closed_peer_answers_epipe_without_a_signal() {
    let (lfd, port) = listener();
    let client = socket_tcp_v4().unwrap();
    if connect_nonblock(client, LOOPBACK, port).unwrap() == Connect::InProgress {
        wait_for(client, POLLOUT);
        connect_result(client).unwrap();
    }
    wait_for(lfd, POLLIN);
    let server = accept_nonblock(lfd).unwrap().unwrap();
    crate::close(server).unwrap();
    // the peer's close is seen first as the end of the stream
    assert_eq!(read_some(client), b"");
    // a write after it may still be taken; the peer answers it with a reset,
    // and a write once the reset is in fails. When it arrives depends on the
    // machine, so write until one fails, bounded by time rather than count
    let start = std::time::Instant::now();
    let e = loop {
        match send(client, b"x") {
            Err(e) => break e.0,
            Ok(_) => {
                assert!(start.elapsed().as_secs() < 10, "no reset in 10 s");
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
    };
    assert!(e == crate::spawn::EPIPE || e == ECONNRESET, "errno {e}");
    crate::close(client).unwrap();
    crate::close(lfd).unwrap();
}

#[test]
fn a_port_nobody_listens_on_refuses() {
    // port 1 is below every ephemeral range, so no client socket is ever
    // given it and a connect cannot meet itself, and no test binds it. A port
    // freed by closing a listener is not safe: a forked child may still hold
    // the listening socket, or a parallel test may be handed the same port
    let client = socket_tcp_v4().unwrap();
    let refused = match connect_nonblock(client, LOOPBACK, 1) {
        Ok(Connect::InProgress) => {
            wait_for(client, POLLOUT);
            connect_result(client).unwrap_err()
        }
        Ok(Connect::Done) => panic!("connected to a closed port"),
        Err(e) => e,
    };
    assert_eq!(refused.0, ECONNREFUSED);
    crate::close(client).unwrap();
}

#[test]
fn a_port_in_use_cannot_be_bound_again() {
    let (lfd, port) = listener();
    let other = socket_tcp_v4().unwrap();
    assert_eq!(bind_v4(other, LOOPBACK, port).unwrap_err().0, EADDRINUSE);
    crate::close(other).unwrap();
    crate::close(lfd).unwrap();
}

#[test]
fn the_address_layout_puts_the_port_in_network_order() {
    let sa = os::sockaddr_in([10, 1, 2, 3], 0x1f90);
    assert_eq!(&sa[2..8], &[0x1f, 0x90, 10, 1, 2, 3]);
    assert_eq!(&sa[8..], &[0; 8]);
}

/// `fcntl(fd, F_GETFD)` has FD_CLOEXEC set; both values are 1 on Darwin
/// and Linux.
fn closes_on_exec(fd: i32) -> bool {
    let raw = unsafe { crate::arch::syscall3(crate::sysno::SYS_FCNTL, fd as i64, 1, 0) };
    crate::safe::decode(raw).unwrap() & 1 == 1
}

#[test]
fn sockets_made_and_accepted_close_on_exec() {
    let (lfd, port) = listener();
    assert!(closes_on_exec(lfd));
    let client = socket_tcp_v4().unwrap();
    assert!(closes_on_exec(client));
    if connect_nonblock(client, LOOPBACK, port).unwrap() == Connect::InProgress {
        wait_for(client, POLLOUT);
        connect_result(client).unwrap();
    }
    wait_for(lfd, POLLIN);
    let server = accept_nonblock(lfd).unwrap().unwrap();
    assert!(closes_on_exec(server));
    crate::close(server).unwrap();
    crate::close(client).unwrap();
    crate::close(lfd).unwrap();
}
