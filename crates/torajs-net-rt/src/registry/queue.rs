//! The sockets on the loop's completion queue: a listener registers its
//! accept, a connection its read once it is up, and a socket waits for
//! room to write (or for its handshake to end) while it has output
//! left. What comes of them arrives through [`on_rx`] and [`on_tx`]
//! instead of calls the registry makes on readiness.
//!
//! A completion record lives in its handle, which the slab keeps in a
//! box of its own, so the record stays at one address from the
//! registration until the handle goes. A callback reads only the id
//! from that address and finds the handle by id: the slot may have been
//! freed and reused since, and then the id names nothing.

use super::{Event, Handle, Kind, Registry};
use crate::stats;
use torajs_ioq::{Completion, Ioq};
use torajs_syscall::net;
use torajs_syscall::{Errno, close};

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

/// Turn the queue once for `reg`, waiting at most `timeout_ms`
/// milliseconds, as the host loop turns it for the process's registry.
#[cfg(test)]
pub(crate) fn turn_for(reg: &mut Registry, timeout_ms: i32) {
    OWNER.set(reg as *mut Registry);
    unsafe { Ioq::turn(io(), timeout_ms) }.unwrap();
    OWNER.set(core::ptr::null_mut());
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

/// A write-side completion of the handle whose `tx` is `rec`: room to
/// write, or the handshake's end.
pub(super) unsafe extern "C" fn on_tx(rec: *mut Completion, res: i64, _buf: *const u8) {
    let h = unsafe { rec.byte_sub(core::mem::offset_of!(Handle, tx)) } as *const Handle;
    // the id only: the handle is reached again through its slot
    let id = unsafe { (*h).id };
    let reg = owner();
    let Some(at) = reg.at(id) else {
        return;
    };
    reg.tx_done(at, res);
    reg.handles.recount(at);
}

impl Registry {
    /// Register the read of the handle at `at`, which is in the slab
    /// and connected.
    pub(super) fn watch(&mut self, at: usize) {
        let h = &mut self.handles[at];
        unsafe { (*io()).recv(&mut h.rx, h.fd) }
    }

    /// Register the listener's accept again on `fd`, a descriptor that
    /// is not open: the kernel refuses the registration and the next
    /// turn ends the record with the failure.
    #[cfg(test)]
    pub(crate) fn accept_refused(&mut self, id: u64, fd: i32) {
        let at = self.at(id).unwrap();
        let h = &mut self.handles[at];
        unsafe {
            (*io()).close(&mut h.rx);
            (*io()).accept(&mut h.rx, fd);
        }
    }

    fn rx_done(&mut self, at: usize, res: i64, buf: *const u8) {
        let listener = matches!(self.handles[at].kind, Kind::Listener { .. });
        // a closing connection drops what arrives, the end included; a
        // closing listener closes what it accepted
        if self.handles[at].closing {
            if listener && res >= 0 {
                let _ = close(res as i32);
            }
            return;
        }
        if listener {
            self.accepted(at, res);
        } else if self.handles[at].stream.is_some() {
            self.stream_rx(at, res, buf);
        } else {
            self.received(at, res, buf);
        }
    }

    /// An accept completion of the listener at `at`: a connection, or
    /// `-errno` after which the queue has paused the accept and the
    /// listener rests through the next wait the module makes.
    pub(super) fn accepted(&mut self, at: usize, res: i64) {
        if res >= 0 {
            // the slab may grow here: no reference into it is held across
            self.add_accepted(res as i32, at);
            return;
        }
        let h = &mut self.handles[at];
        h.kind = Kind::Listener { stalled: true };
        let id = h.id;
        self.stalled.push(id);
    }

    /// A write-side completion of the handle at `at`: end the handshake
    /// of a connection being made, then write what is left. `res < 0`
    /// is the errno of a wait that could not be set up.
    fn tx_done(&mut self, at: usize, res: i64) {
        let h = &mut self.handles[at];
        if let Kind::Opened { connecting: true } = h.kind {
            let done = if res < 0 {
                Err(Errno(-res as i32))
            } else {
                net::connect_result(h.fd)
            };
            stats::io(&done);
            if let Err(Errno(e)) = done {
                return self.fail(at, e);
            }
            h.kind = Kind::Opened { connecting: false };
            if h.stream.is_some() {
                self.stream_ready.push_back(Event::Connected { id: h.id });
            }
            self.watch(at);
        } else if res < 0 {
            // no wait for room: the write fails
            return if self.handles[at].stream.is_some() {
                self.write_failed(at, -res as i32)
            } else {
                self.fail(at, -res as i32)
            };
        }
        let h = &self.handles[at];
        if !h.out.is_empty() || h.stream.is_some() {
            self.flushed(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Registry;
    use std::os::fd::IntoRawFd;

    #[test]
    fn a_closing_listener_closes_what_it_accepts() {
        let mut reg = Registry::default();
        let listener = reg.listen([127, 0, 0, 1], 0, 4).unwrap();
        let port = reg.local_port(listener).unwrap();
        let peer = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        // a descriptor standing for the connection an accept answered
        let fd = peer.try_clone().unwrap().into_raw_fd();
        let at = reg.at(listener).unwrap();
        reg.handles[at].closing = true;
        reg.rx_done(at, i64::from(fd), core::ptr::null());
        assert_eq!(torajs_syscall::close(fd), Err(torajs_syscall::Errno(9)));
        assert!(reg.ready.is_empty(), "{:?}", reg.ready);
        reg.handles.recount(at);
        reg.reap();
        assert!(reg.is_idle());
    }
}
