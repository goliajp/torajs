//! Starting a child process and exchanging bytes with it over pipes:
//! the pieces `child_process`'s synchronous calls are built from. The
//! per-OS halves sit in `spawn/darwin.rs` (`posix_spawnp` from
//! libSystem) and `spawn/linux.rs` (raw `clone` + `execve`); the
//! runtime crates above call these and name no OS themselves.
//!
//! Nothing here keeps state between calls; every buffer is the
//! caller's.

use core::ffi::{CStr, c_char};

use crate::Errno;

#[cfg(target_os = "macos")]
mod darwin;
#[cfg(target_os = "macos")]
use darwin as os;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as os;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use windows as os;

/// `poll` events, the same bits on Darwin and Linux.
pub const POLLIN: i16 = 0x01;
pub const POLLOUT: i16 = 0x04;
pub const POLLERR: i16 = 0x08;
pub const POLLHUP: i16 = 0x10;
pub const POLLNVAL: i16 = 0x20;

/// `struct pollfd`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PollFd {
    pub fd: i32,
    pub events: i16,
    pub revents: i16,
}

/// Where one of a child's standard streams comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stdio {
    /// The parent's own descriptor of the same number.
    Inherit,
    /// This descriptor of the parent, duplicated onto the stream.
    Fd(i32),
}

/// One program to start. `argv` and `envp` end with a null pointer.
#[derive(Debug, Clone, Copy)]
pub struct Command<'a> {
    /// The program's file; a name without `/` is not searched for.
    pub path: &'a CStr,
    pub argv: &'a [*const c_char],
    pub envp: &'a [*const c_char],
    /// The child's working directory; `None` keeps the parent's.
    pub cwd: Option<&'a CStr>,
    /// Streams 0, 1 and 2.
    pub stdio: [Stdio; 3],
}

/// How a child ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Code(i32),
    Signal(i32),
}

/// A pipe, `[read end, write end]`, both closed on exec.
#[inline]
pub fn pipe() -> Result<[i32; 2], Errno> {
    os::pipe()
}

/// `/dev/null` opened for reading and writing, closed on exec.
#[inline]
pub fn dev_null() -> Result<i32, Errno> {
    os::dev_null()
}

/// Make reads and writes on `fd` answer `EAGAIN` instead of blocking.
#[inline]
pub fn set_nonblocking(fd: i32) -> Result<(), Errno> {
    os::set_nonblocking(fd)
}

/// Wait without a time limit until one of `fds` is ready; the number
/// of ready entries. An interrupted wait is resumed.
#[inline]
pub fn poll(fds: &mut [PollFd]) -> Result<usize, Errno> {
    os::poll(fds, -1)
}

/// [`poll`] for at most `timeout_ms` milliseconds (negative: no limit).
/// A wait with a limit answers 0 when the limit passes, and also when
/// it is interrupted: its caller works out what is left of it.
#[inline]
pub fn poll_for(fds: &mut [PollFd], timeout_ms: i32) -> Result<usize, Errno> {
    os::poll(fds, timeout_ms)
}

/// Whether `path` is a file the calling user may execute
/// (`access(X_OK)`, and not a directory, which passes that test too).
#[inline]
pub fn executable(path: &CStr) -> bool {
    const S_IFMT: u32 = 0o170000;
    const S_IFDIR: u32 = 0o040000;
    os::executable(path) && os::stat_mode(path).is_ok_and(|mode| mode & S_IFMT != S_IFDIR)
}

/// Start `cmd`; the child's pid. An error the child met before its
/// program started (a missing file, a working directory that does not
/// exist) is answered here, the child already reaped.
///
/// # Safety
/// Every pointer in `cmd.argv` and `cmd.envp` but the last is a
/// NUL-terminated string; every descriptor in `cmd.stdio` is open.
#[inline]
pub unsafe fn spawn(cmd: &Command<'_>) -> Result<i32, Errno> {
    unsafe { os::spawn(cmd) }
}

/// Wait for child `pid` to end and reap it. An interrupted wait is
/// resumed.
#[inline]
pub fn wait(pid: i32) -> Result<Exit, Errno> {
    let status = os::wait4(pid)?;
    Ok(decode_status(status))
}

/// `WIFSIGNALED` / `WTERMSIG` / `WEXITSTATUS`, the same encoding on
/// Darwin and Linux. A stopped child is not reported: the wait asks
/// for no `WUNTRACED`.
#[inline]
fn decode_status(status: i32) -> Exit {
    match status & 0x7f {
        0 => Exit::Code((status >> 8) & 0xff),
        sig => Exit::Signal(sig),
    }
}

/// While alive, a write to `fd` whose reader has gone answers `EPIPE`
/// and raises no `SIGPIPE`, whose default action would end the
/// process. On Darwin the descriptor carries that itself; on Linux the
/// calling thread blocks the signal and, on drop, takes back the one a
/// failed write left pending.
pub struct QuietPipe {
    _held: os::QuietPipe,
}

impl QuietPipe {
    #[inline]
    pub fn new(fd: i32) -> QuietPipe {
        QuietPipe {
            _held: os::QuietPipe::new(fd),
        }
    }
}

/// The name Node gives signal `sig` (`SIGTERM`).
#[inline]
pub fn signal_name(sig: i32) -> Option<&'static str> {
    os::SIGNALS.get(usize::try_from(sig).ok()?).copied()
}

/// The name and the description libuv gives errno `e` (`ENOENT`, `no
/// such file or directory`), for the errors starting a program can
/// meet. Below 35 the numbers are the same on Darwin and Linux.
#[inline]
pub fn errno_name(e: i32) -> Option<(&'static str, &'static str)> {
    Some(match e {
        1 => ("EPERM", "operation not permitted"),
        2 => ("ENOENT", "no such file or directory"),
        5 => ("EIO", "i/o error"),
        7 => ("E2BIG", "argument list too long"),
        8 => ("ENOEXEC", "exec format error"),
        12 => ("ENOMEM", "not enough memory"),
        13 => ("EACCES", "permission denied"),
        20 => ("ENOTDIR", "not a directory"),
        21 => ("EISDIR", "illegal operation on a directory"),
        22 => ("EINVAL", "invalid argument"),
        23 => ("ENFILE", "file table overflow"),
        24 => ("EMFILE", "too many open files"),
        26 => ("ETXTBSY", "text file is busy"),
        os::EAGAIN => ("EAGAIN", "resource temporarily unavailable"),
        os::ELOOP => ("ELOOP", "too many symbolic links encountered"),
        os::ENAMETOOLONG => ("ENAMETOOLONG", "name too long"),
        _ => return None,
    })
}

/// `EAGAIN`, which a non-blocking descriptor answers when it is not
/// ready, and `EPIPE`, which a write answers when the reader has gone.
pub const EAGAIN: i32 = os::EAGAIN;
pub const EPIPE: i32 = 32;

#[cfg(test)]
mod tests;
