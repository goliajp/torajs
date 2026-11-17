use super::*;
use torajs_syscall::spawn::poll_for;

const EBADF: i64 = 9;

fn wait_fds(q: *mut Ioq) -> Vec<PollFd> {
    let mut fds = Vec::new();
    unsafe {
        (*q).poll_fds(|fd, events| {
            fds.push(PollFd {
                fd,
                events,
                revents: 0,
            })
        })
    };
    fds
}

/// How many of the queue's wait descriptors are ready, without waiting.
fn ready(q: *mut Ioq) -> usize {
    let mut fds = wait_fds(q);
    let n = poll_for(&mut fds, 0).unwrap();
    assert_eq!(n, fds.iter().filter(|p| p.revents != 0).count());
    n
}

fn submit(q: *mut Ioq) {
    unsafe { (*q).submit() }.unwrap();
}

fn close_rec(q: *mut Ioq, p: &Handle) {
    assert!(unsafe { (*q).close(p.rec()) }, "free to release");
}

#[test]
fn a_registration_submitted_without_a_turn_wakes_a_poll_on_the_wait_descriptors() {
    let q = queue();
    assert!(wait_fds(q).is_empty(), "nothing to wait on yet");
    let [r, w] = nb_pipe();
    put(w, b"x");
    let p = probe(q, r);
    unsafe { (*q).recv(p.rec(), r) };
    let fds = wait_fds(q);
    assert_eq!(fds.len(), 1);
    assert_eq!(fds[0].events, POLLIN);
    if KQ {
        assert_ne!(fds[0].fd, r, "the kqueue descriptor");
        // the registration is still in the change table
        assert_eq!(ready(q), 0);
    } else {
        assert_eq!(fds[0].fd, r);
    }
    submit(q);
    assert_eq!(ready(q), 1);
    assert!(p.log().is_empty(), "submit runs nothing");
    assert_eq!(turn(q, 0), 1);
    assert_eq!(p.data(), b"x");
    assert_eq!(ready(q), 0);
    put(w, b"y");
    assert_eq!(ready(q), 1);
    assert_eq!(turn(q, 0), 1);
    assert_eq!(p.data(), b"xy");
    // nothing new: submit does not enter the kernel and nothing is ready
    submit(q);
    assert_eq!(ready(q), 0);
    close_rec(q, &p);
    assert!(unsafe { (*q).close(p.rec()) }, "closing twice answers true");
    close_all(&[r, w]);
    free(q);
}

#[test]
fn the_poll_backend_waits_on_what_each_record_waits_for() {
    if KQ {
        return;
    }
    let q = queue();
    let [r, w] = nb_pipe();
    let reader = probe(q, r);
    let writer = probe(q, w);
    unsafe {
        (*q).recv(reader.rec(), r);
        (*q).writable(writer.rec(), w);
    }
    let got: Vec<(i32, i16)> = wait_fds(q).iter().map(|p| (p.fd, p.events)).collect();
    assert_eq!(got, [(r, POLLIN), (w, POLLOUT)]);
    turn_until(q, 3, || writer.log() == [0]);
    unsafe { (*q).pause(reader.rec()) };
    assert!(wait_fds(q).is_empty(), "paused and fired waits drop out");
    close_rec(q, &reader);
    close_rec(q, &writer);
    close_all(&[r, w]);
    free(q);
}

#[test]
fn a_read_left_for_the_next_turn_is_a_backlog() {
    let q = queue();
    let (client, server) = big_pair();
    let sent = pattern(600_000);
    let at = send_some(client, &sent);
    assert!(at > READ_MAX);
    settle();
    let p = probe(q, server);
    unsafe { (*q).recv(p.rec(), server) };
    assert!(!unsafe { (*q).has_backlog() });
    turn(q, 1000);
    assert_eq!(p.data_len(), READ_MAX);
    assert!(unsafe { (*q).has_backlog() });
    turn_until(q, 10, || p.data_len() == at);
    assert!(!unsafe { (*q).has_backlog() });
    close_rec(q, &p);
    close_all(&[client, server]);
    free(q);
}

#[test]
fn a_registration_the_kernel_refuses_at_submit_is_a_backlog() {
    if !KQ {
        return;
    }
    let q = queue();
    let bad = probe(q, 9999);
    unsafe { (*q).recv(bad.rec(), 9999) };
    assert!(!unsafe { (*q).has_backlog() });
    submit(q);
    assert!(unsafe { (*q).has_backlog() });
    assert!(bad.log().is_empty(), "reported from the next turn");
    assert_eq!(turn(q, 0), 1);
    assert_eq!(bad.log(), [-EBADF]);
    assert!(!unsafe { (*q).has_backlog() });
    close_rec(q, &bad);
    free(q);
}

/// Connect to `port` on a fresh socket that must take number `fd`, and
/// register a recv for it; the accepted end sends it one byte.
fn reuse(q: *mut Ioq, lfd: i32, port: u16, fd: i32) -> (Handle, i32) {
    let c = tcp_connect(port);
    assert_eq!(c, fd, "the number is reused");
    wait_for(lfd, POLLIN);
    let s = accept_nonblock(lfd).unwrap().unwrap();
    let p = probe(q, c);
    unsafe { (*q).recv(p.rec(), c) };
    submit(q);
    put(s, b"n");
    turn_until(q, 5, || p.log() == [1]);
    (p, s)
}

#[test]
fn a_socket_closed_with_an_unread_event_never_reports_it_to_the_record() {
    let q = queue();
    let (client, server) = tcp_pair();
    let (lfd, port) = tcp_listener();
    let old = probe(q, server);
    unsafe { (*q).recv(old.rec(), server) };
    submit(q);
    put(client, b"lost");
    wait_for(server, POLLIN);
    // the kernel holds the event; no turn takes it
    assert_eq!(ready(q), 1);
    close_rec(q, &old);
    close_all(&[server]);
    let (new, s) = reuse(q, lfd, port, server);
    for _ in 0..3 {
        turn(q, 20);
    }
    assert!(old.log().is_empty(), "{:?}", old.log());
    assert_eq!(new.log(), [1]);
    assert_eq!(new.data(), b"n");
    close_rec(q, &new);
    close_all(&[server, s, client, lfd]);
    free(q);
}

/// Fill `fd`'s send buffer until it stays full: loopback moves bytes on
/// to the peer's receive buffer, which grows by itself, after `send`
/// has already answered `EAGAIN`.
fn fill(fd: i32) {
    let filler = vec![0u8; 1 << 16];
    loop {
        while send_some(fd, &filler) > 0 {}
        settle();
        let mut fds = [PollFd {
            fd,
            events: POLLOUT,
            revents: 0,
        }];
        if poll_for(&mut fds, 0).unwrap() == 0 {
            return;
        }
    }
}

#[test]
fn a_socket_closed_with_an_armed_write_wait_never_reports_it_to_the_record() {
    let q = queue();
    let (client, server) = tcp_pair();
    let (lfd, port) = tcp_listener();
    fill(client);
    let old = probe(q, client);
    unsafe { (*q).writable(old.rec(), client) };
    submit(q);
    assert_eq!(ready(q), 0, "the send buffer is full");
    close_rec(q, &old);
    close_all(&[client]);
    // the reused number is writable at once: a write filter left on it
    // would fire for the old record
    let (new, s) = reuse(q, lfd, port, client);
    for _ in 0..3 {
        turn(q, 20);
    }
    assert!(old.log().is_empty(), "{:?}", old.log());
    assert_eq!(new.log(), [1]);
    close_rec(q, &new);
    close_all(&[client, s, server, lfd]);
    free(q);
}
