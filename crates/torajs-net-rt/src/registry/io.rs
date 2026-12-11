//! What a wait arms each socket for, and the writes (and the reads of
//! a closing connection) that do not wait.

use torajs_syscall::Errno;
use torajs_syscall::net::{self, Shutdown};
use torajs_syscall::spawn::{EAGAIN, POLLIN, POLLOUT};

use super::{EINTR, Handle, Kind};
use crate::stats;

/// Input read and dropped at most as a connection closes, so that
/// unread bytes do not turn the close into a reset that loses the reply.
const LINGER_READ: usize = 64 * 1024;

/// Half-close a connection and read off what has already arrived,
/// without waiting: closing over unread input sends a reset, which can
/// destroy the reply before the peer reads it.
pub(super) fn linger(fd: i32) {
    if net::shutdown(fd, Shutdown::Write).is_err() {
        return;
    }
    let mut chunk = [0u8; 4096];
    let mut taken = 0;
    while taken < LINGER_READ {
        match unsafe { torajs_syscall::read(fd, &mut chunk) } {
            Ok(n) if n > 0 => taken += n,
            Err(Errno(EINTR)) => {}
            _ => return,
        }
    }
}

/// The `poll` events a handle waits for: output to write (or a
/// handshake to end), and input while the module waits (always, for
/// the runtime's own request) and the handle is neither closing nor a
/// resting listener.
pub(super) fn wants(h: &Handle, waiting: bool) -> i16 {
    let want_out = !h.out.is_empty() || matches!(h.kind, Kind::Opened { connecting: true });
    let mut events = if want_out { POLLOUT } else { 0 };
    let reads = (waiting || h.own) && !h.stream.as_ref().is_some_and(|s| s.peer_ended);
    if reads && !h.closing && !matches!(h.kind, Kind::Listener { stalled: true }) {
        events |= POLLIN;
    }
    events
}

/// The `poll` events a handle adds to the wait: a listener's [`wants`],
/// and only output (or a handshake) for any other, whose input comes
/// through the completion queue.
pub(super) fn polled(h: &Handle, waiting: bool) -> i16 {
    let events = wants(h, waiting);
    if matches!(h.kind, Kind::Listener { .. }) {
        events
    } else {
        events & !POLLIN
    }
}

/// A resting listener the module waits on: no descriptor, a limit.
pub(super) fn resting(h: &Handle, waiting: bool) -> bool {
    waiting && !h.closing && matches!(h.kind, Kind::Listener { stalled: true })
}

/// Write as much of the handle's output as the socket takes now. A
/// failed write drops the rest and answers its errno: an HTTP
/// connection's read side reports the failure, a byte stream's write.
pub(super) fn flush(h: &mut Handle) -> Result<(), i32> {
    if matches!(h.kind, Kind::Opened { connecting: true }) {
        return Ok(());
    }
    while !h.out.is_empty() {
        let sent = net::send(h.fd, &h.out);
        stats::io(&sent);
        match sent {
            Ok(n) => {
                h.out.drain(..n);
                if let Some(s) = &mut h.stream {
                    s.taken += n as u64;
                }
            }
            Err(Errno(EAGAIN)) => return Ok(()),
            Err(Errno(EINTR)) => {}
            Err(Errno(e)) => {
                h.out.clear();
                return Err(e);
            }
        }
    }
    Ok(())
}
