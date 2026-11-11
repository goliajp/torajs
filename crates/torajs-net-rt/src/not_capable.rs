//! The kernel a `--deny-net` build links in place of
//! `__torajs_net_listen` (the `net-listen` capability) and
//! `__torajs_net_connect` (`net-out`): no socket is opened, and the
//! module, reading [`NOT_CAPABLE`], hands the program a `NotCapable`
//! error naming the capability. Every other kernel acts on a handle
//! only these two hand out, so with them refused none is reachable.

use crate::NOT_CAPABLE;

/// `listen(host, port, backlog)` or `connect(host, port)` under
/// `--deny-net`: the arguments are never read.
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_net_not_capable() -> f64 {
    NOT_CAPABLE
}
