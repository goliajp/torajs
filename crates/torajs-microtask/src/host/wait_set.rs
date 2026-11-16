//! The descriptors one wait of the host loop polls: the sources add
//! theirs while they arm, and read what the wait saw while they dispatch.

use core::ffi::c_void;
use core::ptr;
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};

use torajs_syscall::Errno;
use torajs_syscall::spawn::{PollFd, poll_for};

use crate::realloc;

/// The descriptors of one wait. Its buffer outlives the wait, so a
/// program that waits in a loop allocates it once.
#[repr(C)]
pub struct WaitSet {
    fds: *mut PollFd,
    pub(super) len: usize,
    cap: usize,
}

static WAIT_FDS: AtomicPtr<PollFd> = AtomicPtr::new(ptr::null_mut());
static WAIT_CAP: AtomicUsize = AtomicUsize::new(0);

impl WaitSet {
    pub(super) fn take() -> WaitSet {
        WaitSet {
            fds: WAIT_FDS.load(Ordering::Relaxed),
            len: 0,
            cap: WAIT_CAP.load(Ordering::Relaxed),
        }
    }

    pub(super) fn put_back(self) {
        WAIT_FDS.store(self.fds, Ordering::Relaxed);
        WAIT_CAP.store(self.cap, Ordering::Relaxed);
    }

    /// Add `fd`, waited on for `events`; its slot.
    pub fn add(&mut self, fd: i32, events: i16) -> usize {
        if self.len == self.cap {
            self.grow();
        }
        let slot = self.len;
        let entry = PollFd {
            fd,
            events,
            revents: 0,
        };
        // SAFETY: `slot` < `cap`, the buffer's length
        unsafe { self.fds.add(slot).write(entry) };
        self.len += 1;
        slot
    }

    #[cold]
    fn grow(&mut self) {
        let elem = core::mem::size_of::<PollFd>();
        let cap = if self.cap == 0 { 8 } else { self.cap * 2 };
        let old = self.fds as *mut c_void;
        self.fds = unsafe { realloc(old, self.cap * elem, cap * elem) } as *mut PollFd;
        self.cap = cap;
    }

    /// The events the wait saw on `slot`.
    pub fn revents(&self, slot: usize) -> i16 {
        // SAFETY: the caller's slot came from `add` in this wait
        unsafe { (*self.fds.add(slot)).revents }
    }

    /// Poll the descriptors added, for at most `limit` milliseconds
    /// (negative: no limit); how many became ready.
    pub(super) fn wait(&mut self, limit: i32) -> Result<usize, Errno> {
        let fds: &mut [PollFd] = if self.len == 0 {
            &mut []
        } else {
            // SAFETY: the first `len` entries are written
            unsafe { core::slice::from_raw_parts_mut(self.fds, self.len) }
        };
        super::stats::waited(poll_for(fds, limit))
    }
}

/// Add `fd`, waited on for `events` (`poll` bits), to the wait being
/// armed; its slot, for [`__torajs_wait_set_revents`].
///
/// # Safety
/// `set` is the set an `arm` call was handed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_wait_set_add(set: *mut WaitSet, fd: i32, events: i16) -> u32 {
    unsafe { (*set).add(fd, events) as u32 }
}

/// The events the wait saw on `slot`.
///
/// # Safety
/// `set` is the set a `dispatch` call was handed; `slot` came from
/// [`__torajs_wait_set_add`] in the same wait.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_wait_set_revents(set: *const WaitSet, slot: u32) -> i16 {
    unsafe { (*set).revents(slot as usize) }
}
