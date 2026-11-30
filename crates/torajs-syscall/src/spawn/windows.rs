//! The Windows half of starting a child process. `CreateProcessW` and
//! the pipe plumbing are not done yet: every call that would start or
//! wire up a child answers `ENOSYS`.

use core::ffi::CStr;
use core::ptr;
use core::sync::atomic::{AtomicIsize, Ordering};

use super::{Command, PollFd};
use crate::Errno;
use crate::sysno::ENOSYS;
use crate::win32::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CloseHandle, CreateWaitableTimerExW, Handle, INFINITE,
    SetWaitableTimer, Sleep, TIMER_ALL_ACCESS, WAIT_OBJECT_0, WaitForSingleObject,
};

pub(super) use crate::sysno::{EAGAIN, ELOOP, ENAMETOOLONG};

/// A Windows child ends with an exit code, never by a signal, so no
/// signal number is named.
pub(super) const SIGNALS: [&str; 0] = [];

#[inline]
pub(super) fn pipe() -> Result<[i32; 2], Errno> {
    Err(Errno(ENOSYS))
}

#[inline]
pub(super) fn dev_null() -> Result<i32, Errno> {
    Err(Errno(ENOSYS))
}

#[inline]
pub(super) fn set_nonblocking(_fd: i32) -> Result<(), Errno> {
    Err(Errno(ENOSYS))
}

/// No descriptor can be waited on yet, so only a wait on an empty set
/// is answered: it is a sleep for the limit, then 0.
pub(super) fn poll(fds: &mut [PollFd], timeout_ms: i32) -> Result<usize, Errno> {
    if !fds.is_empty() {
        return Err(Errno(ENOSYS));
    }
    match timeout_ms {
        0 => {}
        ms if ms < 0 => unsafe { Sleep(INFINITE) },
        ms => sleep(ms as u32),
    }
    Ok(0)
}

/// The high-resolution timer a sleep waits on, or 0. Taken out for a
/// wait and put back after it, so two threads never share one.
static TIMER: AtomicIsize = AtomicIsize::new(0);

/// `Sleep` waits whole clock ticks (about 15.6 ms by default); a
/// high-resolution waitable timer ends close to the limit. Systems
/// before Windows 10 1803 cannot create one and get `Sleep`.
fn sleep(ms: u32) {
    let timer = match TIMER.swap(0, Ordering::Acquire) {
        0 => high_resolution_timer(),
        h => h,
    };
    if timer == 0 {
        unsafe { Sleep(ms) };
        return;
    }
    // negative: relative to now, in 100 ns units
    let due = -10_000 * i64::from(ms);
    let waited = unsafe { SetWaitableTimer(timer, &due, 0, ptr::null(), ptr::null(), 0) } != 0
        && unsafe { WaitForSingleObject(timer, INFINITE) } == WAIT_OBJECT_0;
    if !waited {
        unsafe { CloseHandle(timer) };
        unsafe { Sleep(ms) };
        return;
    }
    if TIMER
        .compare_exchange(0, timer, Ordering::Release, Ordering::Relaxed)
        .is_err()
    {
        unsafe { CloseHandle(timer) };
    }
}

fn high_resolution_timer() -> Handle {
    unsafe {
        CreateWaitableTimerExW(
            ptr::null(),
            ptr::null(),
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
            TIMER_ALL_ACCESS,
        )
    }
}

#[inline]
pub(super) fn executable(_path: &CStr) -> bool {
    false
}

#[inline]
pub(super) fn stat_mode(_path: &CStr) -> Result<u32, Errno> {
    Err(Errno(ENOSYS))
}

#[inline]
pub(super) fn wait4(_pid: i32) -> Result<i32, Errno> {
    Err(Errno(ENOSYS))
}

#[inline]
pub(super) unsafe fn spawn(_cmd: &Command<'_>) -> Result<i32, Errno> {
    Err(Errno(ENOSYS))
}

/// Windows raises no signal on a write to a pipe whose reader has gone.
pub(super) struct QuietPipe;

impl QuietPipe {
    #[inline]
    pub(super) fn new(_fd: i32) -> QuietPipe {
        QuietPipe
    }
}
