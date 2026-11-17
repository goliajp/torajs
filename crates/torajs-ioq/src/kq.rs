//! The kqueue backend. A recv or accept is one `EVFILT_READ` with
//! `EV_ADD | EV_CLEAR`, made once; a writable wait is one
//! `EVFILT_WRITE` with `EV_ADD | EV_ONESHOT`, which the kernel drops
//! after it fires, so a connection that never fills its send buffer
//! never has a write filter. Changes collect in a 64-entry table that
//! the next wait submits in the same `kevent` call; `udata` is the
//! record.

use core::ffi::c_void;
use core::ptr::null_mut;

use torajs_syscall::Errno;
use torajs_syscall::kq::{
    EV_ADD, EV_CLEAR, EV_EOF, EV_ERROR, EV_ONESHOT, EV_RECEIPT, EVFILT_READ, EVFILT_WRITE, Kevent,
    kevent, kqueue,
};
use torajs_syscall::spawn::POLLIN;

use crate::{AVAIL_UNKNOWN, Completion, Ioq, NO_CHANGE, ops, st};

const TABLE: usize = 64;

#[derive(Debug)]
pub(crate) struct Backend {
    /// −1 until the first registration.
    kq: i32,
    /// [`TABLE`] entries each, allocated with the kqueue.
    changes: *mut Kevent,
    events: *mut Kevent,
    nchanges: usize,
}

impl Backend {
    pub(crate) const fn new() -> Backend {
        Backend {
            kq: -1,
            changes: null_mut(),
            events: null_mut(),
            nchanges: 0,
        }
    }

    fn open(&mut self) -> Result<(), Errno> {
        self.kq = kqueue()?;
        self.changes = Box::into_raw(Box::new([Kevent::ZERO; TABLE])).cast();
        self.events = Box::into_raw(Box::new([Kevent::ZERO; TABLE])).cast();
        Ok(())
    }

    /// The table went to the kernel: no record has a change in it.
    fn submitted(&mut self) {
        for i in 0..self.nchanges {
            let c = unsafe { *self.changes.add(i) };
            unsafe { (*c.udata.cast::<Completion>()).change = NO_CHANGE };
        }
        self.nchanges = 0;
    }
}

/// Queue the change `rec` needs: its read filter, or a one-shot write
/// filter when it is a writable wait.
pub(crate) unsafe fn add(q: &mut Ioq, rec: *mut Completion) -> Result<(), Errno> {
    if q.be.kq < 0 {
        q.be.open()?;
    }
    if q.be.nchanges == TABLE {
        unsafe { flush(q) }?;
    }
    let be = &mut q.be;
    let (fd, state) = unsafe { ((*rec).fd, (*rec).state) };
    let (filter, flags) = if state & st::KIND == st::WRITABLE {
        (EVFILT_WRITE, EV_ADD | EV_ONESHOT)
    } else {
        (EVFILT_READ, EV_ADD | EV_CLEAR)
    };
    let at = be.nchanges;
    unsafe {
        *be.changes.add(at) = Kevent::change(fd, filter, flags, rec.cast::<c_void>());
        (*rec).change = at as u16;
    }
    be.nchanges += 1;
    Ok(())
}

/// Drop `rec`'s unsubmitted change, moving the last entry into its
/// place.
pub(crate) unsafe fn remove(q: &mut Ioq, rec: *mut Completion) {
    let at = unsafe { (*rec).change };
    if at == NO_CHANGE {
        return;
    }
    let be = &mut q.be;
    let at = at as usize;
    let last = be.nchanges - 1;
    unsafe {
        if at != last {
            let moved = *be.changes.add(last);
            *be.changes.add(at) = moved;
            (*moved.udata.cast::<Completion>()).change = at as u16;
        }
        (*rec).change = NO_CHANGE;
    }
    be.nchanges = last;
}

/// Hand the change table to the kernel now; an empty table costs no
/// call.
pub(crate) unsafe fn submit(q: &mut Ioq) -> Result<(), Errno> {
    if q.be.nchanges == 0 {
        return Ok(());
    }
    unsafe { flush(q) }
}

/// The kqueue descriptor polls readable while it holds an event, so it
/// is the one descriptor to wait on; none before the first
/// registration.
pub(crate) fn poll_fds(q: &Ioq, mut f: impl FnMut(i32, i16)) {
    if q.be.kq >= 0 {
        f(q.be.kq, POLLIN);
    }
}

/// Submit the change table without waiting or taking events: with
/// `EV_RECEIPT` the call answers each change and nothing else. A
/// refused change reports from the next turn.
unsafe fn flush(q: &mut Ioq) -> Result<(), Errno> {
    let n = q.be.nchanges;
    let mut receipts = [Kevent::ZERO; TABLE];
    let changes = unsafe { core::slice::from_raw_parts_mut(q.be.changes, n) };
    for c in changes.iter_mut() {
        c.flags |= EV_RECEIPT;
    }
    let got = kevent(q.be.kq, changes, &mut receipts[..n], 0)?;
    q.be.submitted();
    for r in &receipts[..got] {
        if r.flags & EV_ERROR != 0 && r.data != 0 {
            unsafe { q.fail(r.udata.cast::<Completion>(), Errno(r.data as i32)) };
        }
    }
    Ok(())
}

impl Drop for Backend {
    fn drop(&mut self) {
        if self.kq < 0 {
            return;
        }
        let _ = torajs_syscall::close(self.kq);
        unsafe {
            drop(Box::from_raw(self.changes.cast::<[Kevent; TABLE]>()));
            drop(Box::from_raw(self.events.cast::<[Kevent; TABLE]>()));
        }
    }
}

/// One `kevent`: submit the change table, wait, run what came back.
pub(crate) unsafe fn wait(this: *mut Ioq, timeout_ms: i32) -> Result<usize, Errno> {
    let (kq, changes, events, n) = unsafe {
        let be = &mut (*this).be;
        if be.kq < 0 {
            return idle_wait(timeout_ms);
        }
        let n = be.nchanges;
        (be.kq, be.changes, be.events, n)
    };
    let got = {
        let changes = unsafe { core::slice::from_raw_parts(changes, n) };
        let events = unsafe { core::slice::from_raw_parts_mut(events, TABLE) };
        let got = kevent(kq, changes, events, timeout_ms)?;
        unsafe { (*this).be.submitted() };
        got
    };
    let mut ran = 0;
    for i in 0..got {
        let ev = unsafe { *events.add(i) };
        let rec = ev.udata.cast::<Completion>();
        ran += unsafe { dispatch(this, rec, &ev) };
    }
    Ok(ran)
}

unsafe fn dispatch(this: *mut Ioq, rec: *mut Completion, ev: &Kevent) -> usize {
    if ev.flags & EV_ERROR != 0 {
        return unsafe { ops::on_error(rec, ev.data as i32) };
    }
    if ev.filter == EVFILT_WRITE {
        return unsafe { ops::on_write(rec, 0) };
    }
    let avail = (ev.data.max(0) as u64).min(AVAIL_UNKNOWN as u64 - 1) as u32;
    let eof = (ev.flags & EV_EOF != 0).then_some(ev.fflags as i32);
    unsafe { ops::on_read(this, rec, avail, eof) }
}

/// No kqueue yet: nothing registered, so a wait is a sleep.
fn idle_wait(timeout_ms: i32) -> Result<usize, Errno> {
    if timeout_ms != 0 {
        torajs_syscall::spawn::poll_for(&mut [], timeout_ms)?;
    }
    Ok(0)
}
