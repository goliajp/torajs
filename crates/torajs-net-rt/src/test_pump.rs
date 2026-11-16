//! The one wait the tests drive the registry with, made the way the
//! host loop makes it: arm, wait, dispatch.

use torajs_syscall::spawn::{PollFd, poll_for};

use crate::registry::Registry;

/// One wait: `http` and `stream` say whether the module's loop and the
/// stream loop are waiting, `cap_ms` bounds the wait (negative: only
/// the registry's own deadline bounds it). Answers false, without
/// waiting, when there is no descriptor to wait on and no deadline.
pub(crate) fn pump(reg: &mut Registry, http: bool, stream: bool, cap_ms: i32) -> bool {
    reg.stream_waiting = stream;
    let mut fds: Vec<PollFd> = Vec::new();
    let limit = reg.arm(http, |fd, events| {
        fds.push(PollFd {
            fd,
            events,
            revents: 0,
        });
        (fds.len() - 1) as u32
    });
    if fds.is_empty() && limit < 0 {
        return false;
    }
    let wait = match (limit, cap_ms) {
        (l, c) if l >= 0 && c >= 0 => l.min(c),
        (l, _) if l >= 0 => l,
        (_, c) => c,
    };
    poll_for(&mut fds, wait).unwrap();
    reg.dispatch(|slot| fds[slot as usize].revents);
    true
}
