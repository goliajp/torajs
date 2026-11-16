//! These tests double as probes of kernel behaviour the completion
//! queue above relies on: what `data` counts, when an event for an
//! already-ready descriptor comes back, what `fflags` holds next to
//! `EV_EOF`, and whether an interrupted call has applied its changes.

use super::*;
use crate::net::{
    Connect, ECONNRESET, accept_nonblock, bind_v4, connect_nonblock, getsockname_port, listen,
    send, set_reuseaddr, socket_tcp_v4,
};
use crate::spawn::{pipe, set_nonblocking};
use crate::sysno::SYS_SETSOCKOPT;
use core::ptr::null_mut;

const LOOPBACK: [u8; 4] = [127, 0, 0, 1];
const EBADF: isize = 9;

fn tag(n: usize) -> *mut c_void {
    n as *mut c_void
}

fn wait_one(kq: i32, changes: &[Kevent], timeout_ms: i32) -> Option<Kevent> {
    let mut ev = [Kevent::ZERO; 4];
    let n = kevent(kq, changes, &mut ev, timeout_ms).unwrap();
    assert!(n <= 1, "{n} events");
    (n == 1).then_some(ev[0])
}

fn nb_pipe() -> [i32; 2] {
    let p = pipe().unwrap();
    set_nonblocking(p[0]).unwrap();
    set_nonblocking(p[1]).unwrap();
    p
}

fn put(fd: i32, bytes: &[u8]) {
    assert_eq!(unsafe { crate::write(fd, bytes) }.unwrap(), bytes.len());
}

fn tcp_pair() -> (i32, i32) {
    let lfd = socket_tcp_v4().unwrap();
    set_reuseaddr(lfd).unwrap();
    bind_v4(lfd, LOOPBACK, 0).unwrap();
    listen(lfd, 16).unwrap();
    let port = getsockname_port(lfd).unwrap();
    let client = socket_tcp_v4().unwrap();
    let _ = connect_nonblock(client, LOOPBACK, port).unwrap();
    let kq = kqueue().unwrap();
    let ch = [Kevent::change(lfd, EVFILT_READ, EV_ADD, null_mut())];
    wait_one(kq, &ch, 5000).expect("a pending connection");
    let server = accept_nonblock(lfd).unwrap().unwrap();
    crate::close(kq).unwrap();
    crate::close(lfd).unwrap();
    (client, server)
}

#[test]
fn read_data_is_the_unread_total_and_comes_back_in_the_adding_call() {
    let [r, w] = nb_pipe();
    put(w, b"hello");
    let kq = kqueue().unwrap();
    // R2: the fd is ready when it is added; the same call answers it
    let add = [Kevent::change(r, EVFILT_READ, EV_ADD | EV_CLEAR, tag(7))];
    let ev = wait_one(kq, &add, 0).expect("ready at add");
    assert_eq!(ev.ident, r as usize);
    assert_eq!(ev.filter, EVFILT_READ);
    assert_eq!(ev.data, 5);
    assert_eq!(ev.udata, tag(7));
    // EV_CLEAR: fetched once, quiet until more arrives
    assert_eq!(wait_one(kq, &[], 0), None);
    put(w, b"abc");
    // `data` is the total unread, not what arrived since the last fetch
    assert_eq!(wait_one(kq, &[], 0).unwrap().data, 8);
    let mut buf = [0u8; 8];
    assert_eq!(unsafe { crate::read(r, &mut buf) }.unwrap(), 8);
    assert_eq!(wait_one(kq, &[], 0), None);
    for fd in [r, w, kq] {
        crate::close(fd).unwrap();
    }
}

#[test]
fn a_closed_writer_gives_eof_with_zero_fflags() {
    let [r, w] = nb_pipe();
    let kq = kqueue().unwrap();
    let add = [Kevent::change(
        r,
        EVFILT_READ,
        EV_ADD | EV_CLEAR,
        null_mut(),
    )];
    assert_eq!(wait_one(kq, &add, 0), None);
    crate::close(w).unwrap();
    let ev = wait_one(kq, &[], 1000).unwrap();
    assert_ne!(ev.flags & EV_EOF, 0);
    assert_eq!((ev.fflags, ev.data), (0, 0));
    crate::close(r).unwrap();
    crate::close(kq).unwrap();
}

#[test]
fn a_peer_close_gives_eof_with_zero_fflags() {
    let (client, server) = tcp_pair();
    let kq = kqueue().unwrap();
    let add = [Kevent::change(
        server,
        EVFILT_READ,
        EV_ADD | EV_CLEAR,
        null_mut(),
    )];
    assert_eq!(wait_one(kq, &add, 0), None);
    crate::close(client).unwrap();
    let ev = wait_one(kq, &[], 1000).unwrap();
    assert_ne!(ev.flags & EV_EOF, 0);
    // R1, orderly close: no socket error
    assert_eq!((ev.fflags, ev.data), (0, 0));
    crate::close(server).unwrap();
    crate::close(kq).unwrap();
}

/// `SO_LINGER` with a zero time: close sends RST.
fn close_with_reset(fd: i32) {
    const SOL_SOCKET: i64 = 0xffff;
    const SO_LINGER: i64 = 0x0080;
    let linger = [1i32, 0i32];
    let raw = unsafe {
        syscall6(
            SYS_SETSOCKOPT,
            fd as i64,
            SOL_SOCKET,
            SO_LINGER,
            linger.as_ptr() as i64,
            8,
            0,
        )
    };
    decode(raw).unwrap();
    crate::close(fd).unwrap();
}

#[test]
fn a_peer_reset_gives_eof_with_the_socket_error_in_fflags() {
    let (client, server) = tcp_pair();
    let kq = kqueue().unwrap();
    let add = [Kevent::change(
        server,
        EVFILT_READ,
        EV_ADD | EV_CLEAR,
        null_mut(),
    )];
    assert_eq!(wait_one(kq, &add, 0), None);
    close_with_reset(client);
    let ev = wait_one(kq, &[], 1000).unwrap();
    assert_ne!(ev.flags & EV_EOF, 0);
    // R1, reset: fflags is the error a read would answer
    assert_eq!(ev.fflags, ECONNRESET as u32);
    let mut buf = [0u8; 4];
    let read = unsafe { crate::read(server, &mut buf) };
    assert_eq!(read, Err(Errno(ECONNRESET)));
    crate::close(server).unwrap();
    crate::close(kq).unwrap();
}

#[test]
fn a_listener_data_is_the_number_of_pending_connections() {
    let lfd = socket_tcp_v4().unwrap();
    set_reuseaddr(lfd).unwrap();
    bind_v4(lfd, LOOPBACK, 0).unwrap();
    listen(lfd, 16).unwrap();
    let port = getsockname_port(lfd).unwrap();
    let kq = kqueue().unwrap();
    let add = [Kevent::change(lfd, EVFILT_READ, EV_ADD, null_mut())];
    assert_eq!(wait_one(kq, &add, 0), None);
    let clients: Vec<i32> = (0..3)
        .map(|_| {
            let c = socket_tcp_v4().unwrap();
            let r = connect_nonblock(c, LOOPBACK, port).unwrap();
            assert!(matches!(r, Connect::Done | Connect::InProgress));
            c
        })
        .collect();
    let mut seen = 0;
    for _ in 0..200 {
        seen = wait_one(kq, &[], 1000).unwrap().data;
        if seen == 3 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(seen, 3);
    for fd in clients.into_iter().chain([lfd, kq]) {
        crate::close(fd).unwrap();
    }
}

#[test]
fn a_oneshot_write_filter_fires_once() {
    let [r, w] = nb_pipe();
    let kq = kqueue().unwrap();
    let add = [Kevent::change(w, EVFILT_WRITE, EV_ADD | EV_ONESHOT, tag(3))];
    let ev = wait_one(kq, &add, 0).expect("writable");
    assert_eq!((ev.filter, ev.udata), (EVFILT_WRITE, tag(3)));
    assert!(ev.data > 0, "free space {}", ev.data);
    assert_eq!(wait_one(kq, &[], 0), None);
    // the filter is gone: deleting it fails
    let del = [Kevent::change(w, EVFILT_WRITE, EV_DELETE, null_mut())];
    let ev = wait_one(kq, &del, 0).unwrap();
    assert_ne!(ev.flags & EV_ERROR, 0);
    for fd in [r, w, kq] {
        crate::close(fd).unwrap();
    }
}

#[test]
fn a_change_on_a_bad_descriptor_comes_back_as_ev_error() {
    let kq = kqueue().unwrap();
    let add = [Kevent::change(9999, EVFILT_READ, EV_ADD, tag(5))];
    let ev = wait_one(kq, &add, 0).unwrap();
    assert_ne!(ev.flags & EV_ERROR, 0);
    assert_eq!((ev.data, ev.udata), (EBADF, tag(5)));
    // with EV_RECEIPT every change answers, success with data 0
    let [r, w] = nb_pipe();
    put(w, b"x");
    let both = [
        Kevent::change(9999, EVFILT_READ, EV_ADD | EV_RECEIPT, tag(1)),
        Kevent::change(r, EVFILT_READ, EV_ADD | EV_CLEAR | EV_RECEIPT, tag(2)),
    ];
    let mut ev = [Kevent::ZERO; 4];
    assert_eq!(kevent(kq, &both, &mut ev, 0).unwrap(), 2);
    assert_eq!((ev[0].flags & EV_ERROR, ev[0].data), (EV_ERROR, EBADF));
    assert_eq!((ev[1].flags & EV_ERROR, ev[1].data), (EV_ERROR, 0));
    // the receipt call did not deliver the ready event; the next one does
    assert_eq!(wait_one(kq, &[], 0).unwrap().data, 1);
    for fd in [r, w, kq] {
        crate::close(fd).unwrap();
    }
}

#[test]
fn bytes_sent_on_tcp_are_counted_in_data() {
    let (client, server) = tcp_pair();
    let kq = kqueue().unwrap();
    assert_eq!(send(client, &[7u8; 1000]).unwrap(), 1000);
    let add = [Kevent::change(
        server,
        EVFILT_READ,
        EV_ADD | EV_CLEAR,
        null_mut(),
    )];
    let mut data = 0;
    for _ in 0..200 {
        if let Some(ev) = wait_one(kq, &add[..usize::from(data == 0)], 1000) {
            data = ev.data;
        }
        if data == 1000 {
            break;
        }
    }
    assert_eq!(data, 1000);
    for fd in [client, server, kq] {
        crate::close(fd).unwrap();
    }
}

unsafe extern "C" {
    fn sigaction(sig: i32, act: *const [usize; 2], old: *mut [usize; 2]) -> i32;
    fn pthread_self() -> *mut c_void;
    fn pthread_kill(thread: *mut c_void, sig: i32) -> i32;
}

extern "C" fn on_signal(_: i32) {}

/// R3: a `kevent` interrupted by a signal has applied its changes.
#[test]
fn an_interrupted_kevent_has_applied_its_changes() {
    const SIGUSR1: i32 = 30;
    // { handler, mask 0, flags 0 }: no SA_RESTART
    let act = [on_signal as *const () as usize, 0usize];
    assert_eq!(unsafe { sigaction(SIGUSR1, &act, null_mut()) }, 0);
    let [r, w] = nb_pipe();
    let kq = kqueue().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let waiter = std::thread::spawn(move || {
        tx.send(unsafe { pthread_self() } as usize).unwrap();
        let add = [Kevent::change(r, EVFILT_READ, EV_ADD | EV_CLEAR, tag(9))];
        let mut ev = [Kevent::ZERO; 1];
        let ts = [5i64, 0i64];
        unsafe {
            syscall6(
                SYS_KEVENT,
                kq as i64,
                add.as_ptr() as i64,
                1,
                ev.as_mut_ptr() as i64,
                1,
                ts.as_ptr() as i64,
            )
        }
    });
    let thread = rx.recv().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(unsafe { pthread_kill(thread as *mut c_void, SIGUSR1) }, 0);
    assert_eq!(waiter.join().unwrap(), -EINTR);
    put(w, b"z");
    let ev = wait_one(kq, &[], 0).expect("the change was applied");
    assert_eq!((ev.udata, ev.data), (tag(9), 1));
    for fd in [r, w, kq] {
        crate::close(fd).unwrap();
    }
}
