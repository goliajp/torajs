//! How far to read on one readiness event, the same for every backend.
//!
//! A backend reports readiness with the amount the kernel says is
//! waiting (`avail`), or [`AVAIL_UNKNOWN`]. Reading stops when that
//! amount has been taken — with `EV_CLEAR`, bytes that arrive after the
//! event was fetched raise a new event, so no `read` is spent on
//! confirming the socket is empty — or when `read` answers `EAGAIN`, 0
//! or an error. A short read with bytes still owed keeps reading. With
//! the amount unknown, a short read stops. One record reads at most
//! [`READ_MAX`] bytes per turn; the rest goes on the continuation list.
//!
//! The functions take the queue as a pointer and hold no borrow of it
//! or of the record across a callback, which may reach both.

use torajs_syscall::Errno;
use torajs_syscall::net::{ECONNABORTED, EPROTO, accept_nonblock};
use torajs_syscall::spawn::EAGAIN;

use crate::{AVAIL_UNKNOWN, BUF_LEN, Completion, Ioq, READ_MAX, st};

const EINTR: i32 = 4;

/// A read event for `rec`: `avail` waiting, and `eof` the socket error
/// if the stream has ended. Answers the completions it ran.
pub(crate) unsafe fn on_read(
    this: *mut Ioq,
    rec: *mut Completion,
    avail: u32,
    eof: Option<i32>,
) -> usize {
    let state = unsafe { (*rec).state };
    if state & (st::ENDED | st::FAILED) != 0 {
        return 0;
    }
    unsafe {
        (*rec).avail = avail;
        if let Some(e) = eof {
            (*rec).eof_errno = e;
            (*rec).state |= st::EOF;
        }
        (*rec).state |= st::READY;
    }
    if state & (st::PAUSED | st::PENDING) != 0 {
        return 0;
    }
    unsafe { drain(this, rec) }
}

/// A write event for `rec`, or a failed write registration (`res < 0`).
pub(crate) unsafe fn on_write(rec: *mut Completion, res: i64) -> usize {
    let state = unsafe { (*rec).state };
    if state & st::ARMED == 0 {
        return 0;
    }
    unsafe {
        (*rec).state = state & !st::ARMED;
        ((*rec).done)(rec, res, core::ptr::null());
    }
    1
}

/// A change for `rec` that the kernel refused.
pub(crate) unsafe fn on_error(rec: *mut Completion, errno: i32) -> usize {
    if unsafe { (*rec).state } & st::KIND == st::WRITABLE {
        unsafe { on_write(rec, -(errno as i64)) }
    } else if unsafe { (*rec).state } & st::ENDED == 0 {
        unsafe { finish(rec, -(errno as i64)) };
        1
    } else {
        0
    }
}

/// A record taken off the continuation list.
pub(crate) unsafe fn run(this: *mut Ioq, rec: *mut Completion) -> usize {
    let state = unsafe { (*rec).state };
    if state & st::FAILED != 0 {
        unsafe { (*rec).state &= !st::FAILED };
        return unsafe { on_error(rec, (*rec).eof_errno) };
    }
    if state & st::KIND == st::WRITABLE || state & (st::PAUSED | st::ENDED) != 0 {
        return 0;
    }
    unsafe { drain(this, rec) }
}

unsafe fn drain(this: *mut Ioq, rec: *mut Completion) -> usize {
    if unsafe { (*rec).state } & st::KIND == st::ACCEPT {
        unsafe { drain_accept(rec) }
    } else {
        unsafe { drain_recv(this, rec) }
    }
}

/// The last result of a recv or accept.
unsafe fn finish(rec: *mut Completion, res: i64) {
    unsafe {
        (*rec).state = ((*rec).state | st::ENDED) & !st::READY;
        ((*rec).done)(rec, res, core::ptr::null());
    }
}

unsafe fn drain_recv(this: *mut Ioq, rec: *mut Completion) -> usize {
    let buf = unsafe { (*this).buf };
    let fd = unsafe { (*rec).fd };
    let mut budget = READ_MAX;
    let mut ran = 0;
    loop {
        let state = unsafe { (*rec).state };
        if state & (st::PAUSED | st::ENDED) != 0 {
            return ran;
        }
        let avail = unsafe { (*rec).avail };
        if avail == 0 {
            unsafe { (*rec).state &= !st::READY };
            if state & st::EOF != 0 {
                let e = unsafe { (*rec).eof_errno };
                unsafe { finish(rec, if e == 0 { 0 } else { -(e as i64) }) };
                ran += 1;
            }
            return ran;
        }
        if budget == 0 {
            unsafe { (*this).push_pending(rec) };
            return ran;
        }
        let owed = if avail == AVAIL_UNKNOWN {
            BUF_LEN
        } else {
            avail as usize
        };
        let want = owed.min(BUF_LEN).min(budget);
        #[cfg(test)]
        unsafe {
            (*this).reads += 1;
        }
        let got = unsafe { torajs_syscall::read(fd, core::slice::from_raw_parts_mut(buf, want)) };
        match got {
            Ok(0) => {
                unsafe { finish(rec, 0) };
                return ran + 1;
            }
            Ok(n) => {
                let left = if avail == AVAIL_UNKNOWN {
                    if n < want { 0 } else { AVAIL_UNKNOWN }
                } else {
                    avail.saturating_sub(n as u32)
                };
                budget -= n;
                unsafe {
                    (*rec).avail = left;
                    ((*rec).done)(rec, n as i64, buf);
                }
                ran += 1;
            }
            Err(Errno(e)) if e == EAGAIN => unsafe { (*rec).avail = 0 },
            Err(Errno(EINTR)) => {}
            Err(Errno(e)) => {
                unsafe { finish(rec, -(e as i64)) };
                return ran + 1;
            }
        }
    }
}

unsafe fn drain_accept(rec: *mut Completion) -> usize {
    let fd = unsafe { (*rec).fd };
    let mut ran = 0;
    loop {
        let state = unsafe { (*rec).state };
        if state & (st::PAUSED | st::ENDED) != 0 {
            return ran;
        }
        let avail = unsafe { (*rec).avail };
        if avail == 0 {
            unsafe { (*rec).state &= !st::READY };
            return ran;
        }
        let taken = if avail == AVAIL_UNKNOWN {
            AVAIL_UNKNOWN
        } else {
            avail - 1
        };
        match accept_nonblock(fd) {
            Ok(Some(conn)) => {
                unsafe {
                    (*rec).avail = taken;
                    ((*rec).done)(rec, conn as i64, core::ptr::null());
                }
                ran += 1;
            }
            Ok(None) => unsafe { (*rec).avail = 0 },
            Err(Errno(EINTR)) => {}
            Err(Errno(e)) if e == ECONNABORTED || e == EPROTO => unsafe { (*rec).avail = taken },
            Err(Errno(e)) => {
                // the waiting connections raise no new event: keep the
                // count so a resume retries them
                unsafe {
                    (*rec).state |= st::PAUSED;
                    ((*rec).done)(rec, -(e as i64), core::ptr::null());
                }
                return ran + 1;
            }
        }
    }
}
