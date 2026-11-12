//! The Windows half of starting a child process. `CreateProcessW` and
//! the pipe plumbing are not done yet: every call that would start or
//! wire up a child answers `ENOSYS`.

use core::ffi::CStr;

use super::{Command, PollFd};
use crate::Errno;
use crate::sysno::ENOSYS;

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

#[inline]
pub(super) fn poll(_fds: &mut [PollFd], _timeout_ms: i32) -> Result<usize, Errno> {
    Err(Errno(ENOSYS))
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
