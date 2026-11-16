//! The poll backend, for systems without a kqueue backend here and for
//! macOS under `--cfg torajs_ioq_poll`. The registered records sit in a
//! table (each knows its index); every wait rebuilds the `pollfd` array
//! from it, so a wait costs O(registered). Readiness carries no amount:
//! the shared rule reads until a short read or `EAGAIN`.

use torajs_syscall::Errno;
use torajs_syscall::spawn::{POLLIN, POLLNVAL, POLLOUT, PollFd, poll_for};

use crate::{AVAIL_UNKNOWN, Completion, Ioq, ops, st};

const EBADF: i32 = 9;

#[derive(Debug)]
pub(crate) struct Backend {
    recs: Vec<*mut Completion>,
    /// Rebuilt each wait, side by side.
    fds: Vec<PollFd>,
    polled: Vec<*mut Completion>,
}

impl Backend {
    pub(crate) const fn new() -> Backend {
        Backend {
            recs: Vec::new(),
            fds: Vec::new(),
            polled: Vec::new(),
        }
    }

    fn holds(&self, rec: *mut Completion) -> bool {
        let slot = unsafe { (*rec).slot } as usize;
        self.recs.get(slot) == Some(&rec)
    }
}

/// Put `rec` in the table; a re-armed writable wait is there already.
pub(crate) unsafe fn add(q: &mut Ioq, rec: *mut Completion) -> Result<(), Errno> {
    let be = &mut q.be;
    if !be.holds(rec) {
        unsafe { (*rec).slot = be.recs.len() as u32 };
        be.recs.push(rec);
    }
    Ok(())
}

pub(crate) unsafe fn remove(q: &mut Ioq, rec: *mut Completion) {
    let be = &mut q.be;
    if !be.holds(rec) {
        return;
    }
    let slot = unsafe { (*rec).slot } as usize;
    be.recs.swap_remove(slot);
    if let Some(&moved) = be.recs.get(slot) {
        unsafe { (*moved).slot = slot as u32 };
    }
}

/// Nothing to submit: every wait polls the table as it is.
pub(crate) unsafe fn submit(_q: &mut Ioq) -> Result<(), Errno> {
    Ok(())
}

/// Each record that waits for something, with what it waits for.
pub(crate) fn poll_fds(q: &Ioq, mut f: impl FnMut(i32, i16)) {
    for &rec in &q.be.recs {
        let events = interest(rec);
        if events != 0 {
            f(unsafe { (*rec).fd }, events);
        }
    }
}

/// What `rec` waits for now, if anything.
fn interest(rec: *mut Completion) -> i16 {
    let state = unsafe { (*rec).state };
    if state & st::KIND == st::WRITABLE {
        return if state & st::ARMED != 0 { POLLOUT } else { 0 };
    }
    let idle = st::PAUSED | st::ENDED | st::PENDING | st::FAILED;
    if state & idle == 0 { POLLIN } else { 0 }
}

/// One `poll` over the records that wait for something, then run what
/// came back.
pub(crate) unsafe fn wait(this: *mut Ioq, timeout_ms: i32) -> Result<usize, Errno> {
    let ready = unsafe {
        let be = &mut (*this).be;
        be.fds.clear();
        be.polled.clear();
        for &rec in &be.recs {
            let events = interest(rec);
            if events != 0 {
                let fd = (*rec).fd;
                be.fds.push(PollFd {
                    fd,
                    events,
                    revents: 0,
                });
                be.polled.push(rec);
            }
        }
        poll_for(&mut be.fds, timeout_ms)?
    };
    if ready == 0 {
        return Ok(0);
    }
    let mut ran = 0;
    let polled = unsafe { (*this).be.polled.len() };
    for i in 0..polled {
        let (revents, rec) = unsafe {
            let be = &(*this).be;
            (be.fds[i].revents, be.polled[i])
        };
        if revents != 0 {
            ran += unsafe { dispatch(this, rec, revents) };
        }
    }
    Ok(ran)
}

unsafe fn dispatch(this: *mut Ioq, rec: *mut Completion, revents: i16) -> usize {
    if revents & POLLNVAL != 0 {
        return unsafe { ops::on_error(rec, EBADF) };
    }
    if unsafe { (*rec).state } & st::KIND == st::WRITABLE {
        unsafe { ops::on_write(rec, 0) }
    } else {
        unsafe { ops::on_read(this, rec, AVAIL_UNKNOWN, None) }
    }
}
