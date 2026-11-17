//! A completion queue: a source registers an operation once and is told
//! what came of it — bytes received, a connection accepted, room to
//! write — instead of being told a descriptor is ready and doing the
//! `read` / `accept` itself.
//!
//! A [`Completion`] is one operation in progress, embedded in the
//! source's own object; its address is what the kernel carries, so a
//! completion costs one indirect call and no lookup. On macOS the
//! backend is kqueue (one `EV_CLEAR` registration per read, an
//! `EV_ONESHOT` one when a write has filled the socket, changes batched
//! into the next wait); elsewhere, and on macOS under
//! `--cfg torajs_ioq_poll`, it is `poll` over the registered records.
//! The rule for how far to read on one readiness event is shared
//! (`ops.rs`).
//!
//! There is no global state: every queue is a value its owner passes.

use core::ptr::null_mut;

use torajs_syscall::Errno;

mod ops;

#[cfg(all(target_os = "macos", not(torajs_ioq_poll)))]
#[path = "kq.rs"]
mod backend;

#[cfg(any(not(target_os = "macos"), torajs_ioq_poll))]
#[path = "pollset.rs"]
mod backend;

/// Size of the one read buffer a queue owns; a `recv` completion
/// carries at most this many bytes.
pub const BUF_LEN: usize = 64 * 1024;

/// Most bytes one record reads in one turn; the rest waits for the
/// next turn so one busy descriptor cannot starve the others.
pub const READ_MAX: usize = 256 * 1024;

/// What a completion reports. `res >= 0` is the result (bytes, a new
/// descriptor, or 0); `res < 0` is `-errno`. `buf` is set only for a
/// `recv` that read bytes, and is valid until the callback returns.
///
/// The callback may call [`Ioq::pause`], [`Ioq::resume`] and
/// [`Ioq::writable`] on the queue that runs it, but not
/// [`Ioq::close`] or [`Ioq::turn`]: a record leaves the queue only
/// outside a turn.
pub type Done = unsafe extern "C" fn(rec: *mut Completion, res: i64, buf: *const u8);

/// One operation in progress. Create it with [`Completion::new`], keep
/// it at a fixed address while it is registered, and take it out with
/// [`Ioq::close`] before freeing it.
#[repr(C)]
#[derive(Debug)]
pub struct Completion {
    pub done: Done,
    fd: i32,
    state: u16,
    /// Its index in the kqueue change table, or [`NO_CHANGE`].
    change: u16,
    /// Bytes (or connections) the kernel last reported and that are not
    /// taken yet; [`AVAIL_UNKNOWN`] when the backend cannot say.
    avail: u32,
    /// The socket error that came with end of stream, or the errno of a
    /// registration that failed.
    eof_errno: i32,
    /// The continuation list.
    next: *mut Completion,
    /// Its index in the poll backend's record table.
    #[cfg(any(not(target_os = "macos"), torajs_ioq_poll))]
    slot: u32,
}

pub(crate) const NO_CHANGE: u16 = u16::MAX;
pub(crate) const AVAIL_UNKNOWN: u32 = u32::MAX;

/// State bits of a [`Completion`].
pub(crate) mod st {
    pub const KIND: u16 = 0b11;
    pub const RECV: u16 = 1;
    pub const ACCEPT: u16 = 2;
    pub const WRITABLE: u16 = 3;
    /// Registered and not closed.
    pub const LIVE: u16 = 1 << 2;
    pub const PAUSED: u16 = 1 << 3;
    /// Readiness reported and not used up.
    pub const READY: u16 = 1 << 4;
    /// End of stream seen; `avail` is all that is left.
    pub const EOF: u16 = 1 << 5;
    /// A writable wait is in progress.
    pub const ARMED: u16 = 1 << 6;
    /// On the continuation list.
    pub const PENDING: u16 = 1 << 7;
    /// A recv or accept that has reported its last result.
    pub const ENDED: u16 = 1 << 8;
    /// Registration failed; `eof_errno` holds why.
    pub const FAILED: u16 = 1 << 9;
}

impl Completion {
    #[inline]
    pub const fn new(done: Done) -> Completion {
        Completion {
            done,
            fd: -1,
            state: 0,
            change: NO_CHANGE,
            avail: 0,
            eof_errno: 0,
            next: null_mut(),
            #[cfg(any(not(target_os = "macos"), torajs_ioq_poll))]
            slot: 0,
        }
    }

    /// The descriptor it was registered with, or −1.
    #[inline]
    pub fn fd(&self) -> i32 {
        self.fd
    }

    /// Whether it is registered with a queue.
    #[inline]
    pub fn is_live(&self) -> bool {
        self.state & st::LIVE != 0
    }
}

/// One loop's completion queue.
#[derive(Debug)]
pub struct Ioq {
    be: backend::Backend,
    /// [`BUF_LEN`] bytes, allocated with the first registration.
    buf: *mut u8,
    /// Records to read again in the next turn.
    pending: *mut Completion,
    /// The list being worked through in the current turn.
    draining: *mut Completion,
    live: usize,
    /// `read` calls made, for the tests' read-count assertions.
    #[cfg(test)]
    reads: usize,
}

impl Default for Ioq {
    fn default() -> Ioq {
        Ioq::new()
    }
}

impl Ioq {
    /// An empty queue. Nothing is allocated and no kernel object exists
    /// until the first registration.
    #[inline]
    pub const fn new() -> Ioq {
        Ioq {
            be: backend::Backend::new(),
            buf: null_mut(),
            pending: null_mut(),
            draining: null_mut(),
            live: 0,
            #[cfg(test)]
            reads: 0,
        }
    }

    /// Receive on `fd` until the stream ends: one completion per batch
    /// of bytes, `res = 0` when the peer has finished, `-errno` on a
    /// failure; nothing after a result `<= 0`.
    ///
    /// # Safety
    ///
    /// `rec` is valid, not registered, and stays at its address until
    /// [`Ioq::close`]; `fd` is a non-blocking descriptor that stays open
    /// until then.
    pub unsafe fn recv(&mut self, rec: *mut Completion, fd: i32) {
        unsafe { self.register(rec, fd, st::RECV) }
    }

    /// Accept on listening socket `fd`: one completion per new
    /// connection with `res` its descriptor (non-blocking, closed on
    /// exec). A failure other than a connection that died while it
    /// waited reports `-errno` and pauses the record; the waiting
    /// connections are taken after [`Ioq::resume`] (on macOS an `EMFILE`
    /// has already dropped the connection it was accepting).
    ///
    /// # Safety
    ///
    /// As [`Ioq::recv`].
    pub unsafe fn accept(&mut self, rec: *mut Completion, fd: i32) {
        unsafe { self.register(rec, fd, st::ACCEPT) }
    }

    /// One completion with `res = 0` when `fd` can be written (or a
    /// connect on it has finished, either way); `-errno` if the wait
    /// could not be set up. Call it again for the next wait. A call
    /// while a wait is in progress does nothing.
    ///
    /// # Safety
    ///
    /// As [`Ioq::recv`], except that `rec` may already be registered
    /// here with the same `fd`.
    pub unsafe fn writable(&mut self, rec: *mut Completion, fd: i32) {
        let state = unsafe { (*rec).state };
        if state & st::LIVE == 0 {
            unsafe { self.register(rec, fd, st::WRITABLE | st::ARMED) };
        } else if state & st::ARMED == 0 {
            unsafe { (*rec).state |= st::ARMED };
            if let Err(e) = unsafe { backend::add(self, rec) } {
                unsafe { self.fail(rec, e) };
            }
        }
    }

    /// Stop taking data (or connections) for `rec`; readiness that
    /// arrives meanwhile is remembered, not acted on.
    ///
    /// # Safety
    ///
    /// `rec` is registered here.
    #[inline]
    pub unsafe fn pause(&mut self, rec: *mut Completion) {
        unsafe { (*rec).state |= st::PAUSED };
    }

    /// Undo [`Ioq::pause`]; remembered readiness is acted on in the next
    /// turn.
    ///
    /// # Safety
    ///
    /// `rec` is registered here.
    pub unsafe fn resume(&mut self, rec: *mut Completion) {
        let state = unsafe { (*rec).state } & !st::PAUSED;
        unsafe { (*rec).state = state };
        if state & st::READY != 0 && state & (st::ENDED | st::PENDING) == 0 {
            unsafe { self.push_pending(rec) };
        }
    }

    /// Take `rec` out of the queue: drop its unsubmitted change and its
    /// place on the continuation list. The caller closes the descriptor
    /// before the next turn, which drops the kernel's registration; a
    /// change left in the table would otherwise register this record on
    /// whatever socket reuses the descriptor number.
    ///
    /// Answers whether `rec` may be freed now. Both backends here are
    /// done with a record once it is out of the queue and always answer
    /// true; a backend whose kernel still holds an operation on the
    /// record (a completion port reports a cancelled read later) would
    /// answer false, and the owner keeps the record until it is told.
    ///
    /// # Safety
    ///
    /// `rec` is valid; not called from inside a completion callback; the
    /// descriptor is closed before the next turn (the kqueue backend
    /// leaves a submitted registration to that close).
    pub unsafe fn close(&mut self, rec: *mut Completion) -> bool {
        let state = unsafe { (*rec).state };
        if state & st::LIVE == 0 {
            return true;
        }
        unsafe { backend::remove(self, rec) };
        if state & st::PENDING != 0 {
            unsafe {
                unlink(&mut self.pending, rec);
                unlink(&mut self.draining, rec);
            }
        }
        unsafe {
            (*rec).state = 0;
            (*rec).next = null_mut();
        }
        self.live -= 1;
        true
    }

    /// Hand the registrations made since the last turn to the kernel
    /// without waiting or running anything, so that a wait on
    /// [`Ioq::poll_fds`] sees their readiness. A registration the
    /// kernel refuses reports from the next turn. Nothing to hand over
    /// costs no call; the poll backend has nothing to hand over.
    pub fn submit(&mut self) -> Result<(), Errno> {
        unsafe { backend::submit(self) }
    }

    /// The descriptors to wait on, with their `poll` events, for a loop
    /// that waits with `poll` and turns this queue when one is ready:
    /// the kqueue descriptor (none before the first registration), or
    /// under the poll backend each record that waits. Valid after
    /// [`Ioq::submit`], and only while [`Ioq::has_backlog`] is false — a
    /// record on the continuation list has nothing to wait for.
    pub fn poll_fds(&self, f: impl FnMut(i32, i16)) {
        backend::poll_fds(self, f);
    }

    /// Records wait to run in the next turn without any new readiness:
    /// reads left over from the read budget, or registrations that
    /// failed. A loop must not block while this holds.
    #[inline]
    pub fn has_backlog(&self) -> bool {
        !self.pending.is_null()
    }

    /// Enter the kernel once — submitting the changes made since the
    /// last turn and waiting at most `timeout_ms` milliseconds
    /// (negative: no limit) — and run the completions that result; the
    /// number of them. With records left to read from the last turn the
    /// wait does not block.
    ///
    /// Takes a pointer, not `&mut self`, because the callbacks it runs
    /// reach the queue again through the pointer their source keeps.
    ///
    /// # Safety
    ///
    /// `this` is valid and not borrowed elsewhere for the call.
    pub unsafe fn turn(this: *mut Ioq, timeout_ms: i32) -> Result<usize, Errno> {
        let timeout_ms = unsafe {
            let q = &mut *this;
            q.draining = q.pending;
            q.pending = null_mut();
            if q.draining.is_null() { timeout_ms } else { 0 }
        };
        let mut n = match unsafe { backend::wait(this, timeout_ms) } {
            Ok(n) => n,
            Err(e) => {
                unsafe { (*this).pending = (*this).draining };
                return Err(e);
            }
        };
        loop {
            let rec = unsafe { (*this).draining };
            if rec.is_null() {
                return Ok(n);
            }
            unsafe {
                (*this).draining = (*rec).next;
                (*rec).next = null_mut();
                (*rec).state &= !st::PENDING;
                n += ops::run(this, rec);
            }
        }
    }

    /// No record is registered.
    #[inline]
    pub fn is_idle(&self) -> bool {
        self.live == 0
    }

    unsafe fn register(&mut self, rec: *mut Completion, fd: i32, state: u16) {
        if self.buf.is_null() {
            self.buf = Box::into_raw(vec![0u8; BUF_LEN].into_boxed_slice()).cast();
        }
        unsafe {
            (*rec).fd = fd;
            (*rec).state = state | st::LIVE;
            (*rec).change = NO_CHANGE;
            (*rec).avail = 0;
            (*rec).eof_errno = 0;
            (*rec).next = null_mut();
        }
        self.live += 1;
        if let Err(e) = unsafe { backend::add(self, rec) } {
            unsafe { self.fail(rec, e) };
        }
    }

    /// A registration that could not be made reports from the next turn,
    /// never from inside the registering call.
    pub(crate) unsafe fn fail(&mut self, rec: *mut Completion, e: Errno) {
        unsafe {
            (*rec).state |= st::FAILED;
            (*rec).eof_errno = e.0;
            if (*rec).state & st::PENDING == 0 {
                self.push_pending(rec);
            }
        }
    }

    // a callback can pause and resume the record being drained, which
    // queues it before the read budget runs out and queues it again;
    // a second link would cut off the records behind it
    pub(crate) unsafe fn push_pending(&mut self, rec: *mut Completion) {
        if unsafe { (*rec).state } & st::PENDING != 0 {
            return;
        }
        unsafe {
            (*rec).state |= st::PENDING;
            (*rec).next = self.pending;
        }
        self.pending = rec;
    }
}

impl Drop for Ioq {
    fn drop(&mut self) {
        if !self.buf.is_null() {
            let buf = core::ptr::slice_from_raw_parts_mut(self.buf, BUF_LEN);
            drop(unsafe { Box::from_raw(buf) });
        }
    }
}

unsafe fn unlink(head: &mut *mut Completion, rec: *mut Completion) {
    let mut at: *mut *mut Completion = head;
    unsafe {
        while !(*at).is_null() {
            if *at == rec {
                *at = (*rec).next;
                return;
            }
            at = &raw mut (**at).next;
        }
    }
}

#[cfg(test)]
mod tests;
