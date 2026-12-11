//! The sockets on the loop's completion queue: a connection registers
//! its read once it is up, and what arrives comes back through
//! [`on_rx`] instead of a read the registry makes on readiness.
//!
//! A completion record lives in its handle, which the slab keeps in a
//! box of its own, so the record stays at one address from the
//! registration until the handle goes. A callback reads only the id
//! from that address and finds the handle by id: the slot may have been
//! freed and reused since, and then the id names nothing.

use super::{Handle, Registry};
use torajs_ioq::{Completion, Ioq};

pub(super) fn io() -> *mut Ioq {
    unsafe { crate::host_source::__torajs_loop_io() }.cast()
}

/// The registry the callbacks act on: the process's one.
#[cfg(not(test))]
fn owner() -> &'static mut Registry {
    crate::sockets::registry()
}

#[cfg(test)]
thread_local! {
    /// The registry a test turns the queue for, set only during the turn.
    static OWNER: core::cell::Cell<*mut Registry> = const { core::cell::Cell::new(core::ptr::null_mut()) };
}

#[cfg(test)]
fn owner() -> &'static mut Registry {
    let p = OWNER.get();
    assert!(!p.is_null(), "a completion ran outside turn_for");
    unsafe { &mut *p }
}

/// Turn the queue once for `reg`, as the host loop turns it for the
/// process's registry.
#[cfg(test)]
pub(crate) fn turn_for(reg: &mut Registry, timeout_ms: i32) {
    OWNER.set(reg as *mut Registry);
    turn_now(timeout_ms);
    OWNER.set(core::ptr::null_mut());
}

/// Turn the queue once, waiting at most `timeout_ms` milliseconds. No
/// reference to the registry may be held across it: the callbacks take
/// their own.
pub(crate) fn turn_now(timeout_ms: i32) {
    if unsafe { Ioq::turn(io(), timeout_ms) }.is_err() {
        fatal()
    }
}

#[cold]
pub(super) fn fatal() -> ! {
    let msg = b"fatal: the event loop's poll failed\n";
    unsafe { torajs_syscall::extern_api::__torajs_syscall_write(2, msg.as_ptr(), msg.len()) };
    torajs_syscall::extern_api::__torajs_syscall_abort()
}

/// A read completion of the handle whose `rx` is `rec`.
pub(super) unsafe extern "C" fn on_rx(rec: *mut Completion, res: i64, buf: *const u8) {
    let h = unsafe { rec.byte_sub(core::mem::offset_of!(Handle, rx)) } as *const Handle;
    // the id only: the handle is reached again through its slot
    let id = unsafe { (*h).id };
    let reg = owner();
    let Some(at) = reg.at(id) else {
        return;
    };
    reg.rx_done(at, res, buf);
    reg.handles.recount(at);
}

impl Registry {
    /// Register the read of the handle at `at`, which is in the slab
    /// and connected.
    pub(super) fn watch(&mut self, at: usize) {
        let h = &mut self.handles[at];
        unsafe { (*io()).recv(&mut h.rx, h.fd) }
    }

    fn rx_done(&mut self, at: usize, res: i64, buf: *const u8) {
        // a closing connection drops what arrives, the end included
        if self.handles[at].closing {
            return;
        }
        if self.handles[at].stream.is_some() {
            self.stream_rx(at, res, buf);
        } else {
            self.received(at, res, buf);
        }
    }
}
