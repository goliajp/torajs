//! The same tests run against whichever backend is built: kqueue on
//! macOS, poll elsewhere and under `--cfg torajs_ioq_poll`. Assertions
//! that only hold where the kernel reports amounts are under [`KQ`].

use super::*;
use core::ffi::c_void;
use std::time::{Duration, Instant};
use torajs_syscall::net::{
    Connect, accept_nonblock, bind_v4, connect_nonblock, getsockname_port, listen, send,
    set_reuseaddr, socket_tcp_v4,
};
use torajs_syscall::spawn::{EAGAIN, POLLIN, POLLOUT, PollFd, pipe, poll, set_nonblocking};

mod other;
mod recv;
mod submit;

const KQ: bool = cfg!(all(target_os = "macos", not(torajs_ioq_poll)));
const LOOPBACK: [u8; 4] = [127, 0, 0, 1];

#[cfg(target_os = "macos")]
mod os {
    pub const SOL_SOCKET: i32 = 0xffff;
    pub const SO_SNDBUF: i32 = 0x1001;
    pub const SO_RCVBUF: i32 = 0x1002;
    pub const SO_LINGER: i32 = 0x0080;
    pub const RLIMIT_NOFILE: i32 = 8;
    /// the kernel keeps what is asked, up to `kern.ipc.maxsockbuf`
    pub const BUF: i32 = 2 << 20;
}

#[cfg(target_os = "linux")]
mod os {
    pub const SOL_SOCKET: i32 = 1;
    pub const SO_SNDBUF: i32 = 7;
    pub const SO_RCVBUF: i32 = 8;
    pub const SO_LINGER: i32 = 13;
    pub const RLIMIT_NOFILE: i32 = 7;
    /// capped at `rmem_max` (212992 by default), then doubled
    pub const BUF: i32 = 200_000;
}

unsafe extern "C" {
    fn setsockopt(fd: i32, level: i32, name: i32, val: *const c_void, len: u32) -> i32;
    fn getrlimit(res: i32, lim: *mut [u64; 2]) -> i32;
    fn setrlimit(res: i32, lim: *const [u64; 2]) -> i32;
    #[cfg(target_os = "linux")]
    fn fcntl(fd: i32, cmd: i32, arg: i32) -> i32;
}

/// A source object: the record first, then what the test looks at.
#[repr(C)]
struct Probe {
    rec: Completion,
    q: *mut Ioq,
    fd: i32,
    log: Vec<i64>,
    data: Vec<u8>,
    hook: Option<fn(&mut Probe, i64)>,
}

unsafe extern "C" fn record(rec: *mut Completion, res: i64, buf: *const u8) {
    let p = unsafe { &mut *rec.cast::<Probe>() };
    p.log.push(res);
    if res > 0 && !buf.is_null() {
        p.data
            .extend_from_slice(unsafe { core::slice::from_raw_parts(buf, res as usize) });
    }
    if let Some(hook) = p.hook {
        hook(p, res);
    }
}

/// The test's handle on a [`Probe`]: every look goes through the raw
/// pointer, so no reference to the probe is held while a turn writes to
/// it through the record.
struct Handle(*mut Probe);

fn probe(q: *mut Ioq, fd: i32) -> Handle {
    Handle(Box::into_raw(Box::new(Probe {
        rec: Completion::new(record),
        q,
        fd,
        log: Vec::new(),
        data: Vec::new(),
        hook: None,
    })))
}

impl Handle {
    fn rec(&self) -> *mut Completion {
        unsafe { &raw mut (*self.0).rec }
    }

    fn log(&self) -> Vec<i64> {
        unsafe { (*self.0).log.clone() }
    }

    fn data(&self) -> Vec<u8> {
        unsafe { (*self.0).data.clone() }
    }

    fn data_len(&self) -> usize {
        unsafe { (*self.0).data.len() }
    }

    fn set_hook(&self, hook: Option<fn(&mut Probe, i64)>) {
        unsafe { (*self.0).hook = hook };
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        drop(unsafe { Box::from_raw(self.0) });
    }
}

fn queue() -> *mut Ioq {
    Box::into_raw(Box::new(Ioq::new()))
}

fn free(q: *mut Ioq) {
    drop(unsafe { Box::from_raw(q) });
}

fn turn(q: *mut Ioq, timeout_ms: i32) -> usize {
    unsafe { Ioq::turn(q, timeout_ms) }.unwrap()
}

fn reads(q: *mut Ioq) -> usize {
    unsafe { (*q).reads }
}

/// Turn until `done` holds, at most `limit` times.
fn turn_until(q: *mut Ioq, limit: usize, mut done: impl FnMut() -> bool) {
    for _ in 0..limit {
        if done() {
            return;
        }
        turn(q, 1000);
    }
    assert!(done(), "not reached in {limit} turns");
}

fn nb_pipe() -> [i32; 2] {
    let p = pipe().unwrap();
    set_nonblocking(p[0]).unwrap();
    set_nonblocking(p[1]).unwrap();
    p
}

fn put(fd: i32, bytes: &[u8]) {
    assert_eq!(
        unsafe { torajs_syscall::write(fd, bytes) }.unwrap(),
        bytes.len()
    );
}

fn close_all(fds: &[i32]) {
    for &fd in fds {
        torajs_syscall::close(fd).unwrap();
    }
}

fn set_int(fd: i32, name: i32, value: i32) {
    let v = value;
    let r = unsafe { setsockopt(fd, os::SOL_SOCKET, name, (&raw const v).cast(), 4) };
    assert_eq!(r, 0);
}

fn wait_for(fd: i32, events: i16) {
    let mut fds = [PollFd {
        fd,
        events,
        revents: 0,
    }];
    assert_eq!(poll(&mut fds).unwrap(), 1);
}

fn tcp_listener() -> (i32, u16) {
    let lfd = socket_tcp_v4().unwrap();
    set_reuseaddr(lfd).unwrap();
    set_int(lfd, os::SO_RCVBUF, os::BUF);
    bind_v4(lfd, LOOPBACK, 0).unwrap();
    listen(lfd, 16).unwrap();
    (lfd, getsockname_port(lfd).unwrap())
}

fn tcp_connect(port: u16) -> i32 {
    let c = socket_tcp_v4().unwrap();
    set_int(c, os::SO_SNDBUF, os::BUF);
    if connect_nonblock(c, LOOPBACK, port).unwrap() == Connect::InProgress {
        wait_for(c, POLLOUT);
    }
    c
}

/// A connected pair `(client, server)` with large buffers.
fn tcp_pair() -> (i32, i32) {
    let (lfd, port) = tcp_listener();
    let client = tcp_connect(port);
    wait_for(lfd, POLLIN);
    let server = accept_nonblock(lfd).unwrap().unwrap();
    torajs_syscall::close(lfd).unwrap();
    (client, server)
}

/// `(writer, reader)` holding well over [`READ_MAX`] unread: a TCP
/// pair with large buffers on macOS; on Linux, where an unprivileged
/// socket buffer stays near 200 KB, a pipe grown to 1 MiB.
#[cfg(target_os = "macos")]
fn big_pair() -> (i32, i32) {
    tcp_pair()
}

#[cfg(target_os = "linux")]
fn big_pair() -> (i32, i32) {
    const F_SETPIPE_SZ: i32 = 1031;
    let [r, w] = nb_pipe();
    assert!(unsafe { fcntl(w, F_SETPIPE_SZ, 1 << 20) } >= 1 << 20);
    (w, r)
}

fn pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

/// Send all of `bytes`, waiting for room as needed.
fn send_all(fd: i32, bytes: &[u8]) {
    let mut at = 0;
    while at < bytes.len() {
        match send(fd, &bytes[at..]) {
            Ok(n) => at += n,
            Err(e) if e.0 == EAGAIN => wait_for(fd, POLLOUT),
            Err(e) => panic!("send: {e:?}"),
        }
    }
}

/// Send what fits without waiting.
fn send_some(fd: i32, bytes: &[u8]) -> usize {
    let mut at = 0;
    while at < bytes.len() {
        match unsafe { torajs_syscall::write(fd, &bytes[at..]) } {
            Ok(n) => at += n,
            Err(e) if e.0 == EAGAIN => break,
            Err(e) => panic!("send: {e:?}"),
        }
    }
    at
}

fn settle() {
    std::thread::sleep(Duration::from_millis(100));
}

fn elapsed_ms(since: Instant) -> u128 {
    since.elapsed().as_millis()
}
