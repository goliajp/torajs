//! The one wait the tests drive the registry with, made the way the
//! host loop makes it: the limit, one turn of the completion queue,
//! settle.

use crate::registry::{Registry, queue_turn_for};

/// One wait: `http` and `stream` say whether the module's loop and the
/// stream loop are waiting, `cap_ms` bounds the wait (negative: only
/// the registry's own deadline bounds it). Answers false, without
/// waiting, when no socket has anything to wait for and there is no
/// deadline.
pub(crate) fn pump(reg: &mut Registry, http: bool, stream: bool, cap_ms: i32) -> bool {
    reg.stream_waiting = stream;
    let limit = reg.limit(http);
    if !reg.has_wants(http) && limit < 0 {
        return false;
    }
    let wait = match (limit, cap_ms) {
        (l, c) if l >= 0 && c >= 0 => l.min(c),
        (l, _) if l >= 0 => l,
        (_, c) => c,
    };
    queue_turn_for(reg, wait);
    reg.settle();
    true
}
