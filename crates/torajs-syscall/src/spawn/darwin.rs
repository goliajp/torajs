//! The Darwin half of [`super`]. The child is started by libSystem's
//! `posix_spawnp`, which XNU implements as one system call: the file
//! actions duplicate the pipes onto the standard streams, and
//! `POSIX_SPAWN_CLOEXEC_DEFAULT` closes every other descriptor in the
//! child. Waiting, polling and descriptor flags are raw system calls.

use core::ffi::{CStr, c_char, c_void};

use super::{Command, PollFd, Stdio};
use crate::Errno;
use crate::arch::{syscall3, syscall6};
use crate::safe::{decode, open};
use crate::sysno::*;

pub(super) const EAGAIN: i32 = 35;
pub(super) const ELOOP: i32 = 62;
pub(super) const ENAMETOOLONG: i32 = 63;
const EINTR: i64 = 4;

const F_SETFD: i64 = 2;
const F_GETFL: i64 = 3;
const F_SETFL: i64 = 4;
const F_SETNOSIGPIPE: i64 = 73;
const O_NONBLOCK: i64 = 0x0004;
const O_CLOEXEC: i32 = 0x0100_0000;
const X_OK: i64 = 1;
const POSIX_SPAWN_SETSIGDEF: i16 = 0x0004;
const POSIX_SPAWN_CLOEXEC_DEFAULT: i16 = 0x4000;
const SIGPIPE: u32 = 13;

/// Signal names by number (`<sys/signal.h>`); 0 names none.
pub(super) const SIGNALS: [&str; 32] = [
    "",
    "SIGHUP",
    "SIGINT",
    "SIGQUIT",
    "SIGILL",
    "SIGTRAP",
    "SIGABRT",
    "SIGEMT",
    "SIGFPE",
    "SIGKILL",
    "SIGBUS",
    "SIGSEGV",
    "SIGSYS",
    "SIGPIPE",
    "SIGALRM",
    "SIGTERM",
    "SIGURG",
    "SIGSTOP",
    "SIGTSTP",
    "SIGCONT",
    "SIGCHLD",
    "SIGTTIN",
    "SIGTTOU",
    "SIGIO",
    "SIGXCPU",
    "SIGXFSZ",
    "SIGVTALRM",
    "SIGPROF",
    "SIGWINCH",
    "SIGINFO",
    "SIGUSR1",
    "SIGUSR2",
];

// these libSystem names are reached only from `#[inline]` functions, so
// they land in the calling crate's object, not in every archive that
// carries this crate. Both spawn types are `void *` on Darwin.
unsafe extern "C" {
    fn __error() -> *mut i32;
    #[link_name = "pipe"]
    fn pipe_raw(fds: *mut i32) -> i32;
    fn posix_spawn_file_actions_init(fa: *mut *mut c_void) -> i32;
    fn posix_spawn_file_actions_destroy(fa: *mut *mut c_void) -> i32;
    fn posix_spawn_file_actions_adddup2(fa: *mut *mut c_void, fd: i32, to: i32) -> i32;
    fn posix_spawn_file_actions_addinherit_np(fa: *mut *mut c_void, fd: i32) -> i32;
    fn posix_spawn_file_actions_addchdir_np(fa: *mut *mut c_void, path: *const c_char) -> i32;
    fn posix_spawnattr_init(attr: *mut *mut c_void) -> i32;
    fn posix_spawnattr_destroy(attr: *mut *mut c_void) -> i32;
    fn posix_spawnattr_setflags(attr: *mut *mut c_void, flags: i16) -> i32;
    fn posix_spawnattr_setsigdefault(attr: *mut *mut c_void, set: *const u32) -> i32;
    fn posix_spawnp(
        pid: *mut i32,
        path: *const c_char,
        fa: *const *mut c_void,
        attr: *const *mut c_void,
        argv: *const *const c_char,
        envp: *const *const c_char,
    ) -> i32;
}

#[inline]
pub(super) fn pipe() -> Result<[i32; 2], Errno> {
    let mut fds = [-1i32; 2];
    if unsafe { pipe_raw(fds.as_mut_ptr()) } != 0 {
        return Err(Errno(unsafe { *__error() }));
    }
    for fd in fds {
        let raw = unsafe { syscall3(SYS_FCNTL, fd as i64, F_SETFD, 1) };
        if let Err(e) = decode(raw) {
            let _ = crate::close(fds[0]);
            let _ = crate::close(fds[1]);
            return Err(e);
        }
    }
    Ok(fds)
}

#[inline]
pub(super) fn dev_null() -> Result<i32, Errno> {
    unsafe { open(c"/dev/null".as_ptr().cast(), O_RDWR | O_CLOEXEC) }
}

#[inline]
pub(super) fn set_nonblocking(fd: i32) -> Result<(), Errno> {
    let flags = decode(unsafe { syscall3(SYS_FCNTL, fd as i64, F_GETFL, 0) })?;
    decode(unsafe { syscall3(SYS_FCNTL, fd as i64, F_SETFL, flags | O_NONBLOCK) }).map(|_| ())
}

#[inline]
pub(super) fn poll(fds: &mut [PollFd], timeout_ms: i32) -> Result<usize, Errno> {
    // XNU takes only -1 as no limit; any other negative is EINVAL
    let timeout_ms = timeout_ms.max(-1);
    loop {
        let raw = unsafe {
            syscall3(
                SYS_POLL,
                fds.as_mut_ptr() as i64,
                fds.len() as i64,
                timeout_ms as i64,
            )
        };
        if raw != -EINTR {
            return decode(raw).map(|n| n as usize);
        }
        if timeout_ms >= 0 {
            return Ok(0);
        }
    }
}

#[inline]
pub(super) fn executable(path: &CStr) -> bool {
    unsafe { syscall3(SYS_ACCESS, path.as_ptr() as i64, X_OK, 0) == 0 }
}

#[inline]
pub(super) fn stat_mode(path: &CStr) -> Result<u32, Errno> {
    let mut buf = [0u8; STAT_BUF_SIZE];
    let raw = unsafe { syscall3(SYS_STAT64, path.as_ptr() as i64, buf.as_mut_ptr() as i64, 0) };
    decode(raw)?;
    let at = STAT_ST_MODE_OFFSET;
    Ok(u16::from_ne_bytes([buf[at], buf[at + 1]]) as u32)
}

#[inline]
pub(super) fn wait4(pid: i32) -> Result<i32, Errno> {
    let mut status = 0i32;
    loop {
        let raw = unsafe {
            syscall6(
                SYS_WAIT4,
                pid as i64,
                &mut status as *mut i32 as i64,
                0,
                0,
                0,
                0,
            )
        };
        if raw != -EINTR {
            return decode(raw).map(|_| status);
        }
    }
}

/// The streams wired up, `SIGPIPE` back at its default action and
/// every other descriptor closed; `posix_spawnp` answers the error
/// itself, the child never started.
#[inline]
pub(super) unsafe fn spawn(cmd: &Command<'_>) -> Result<i32, Errno> {
    let mut fa: *mut c_void = core::ptr::null_mut();
    let mut attr: *mut c_void = core::ptr::null_mut();
    let mut rc = unsafe { posix_spawn_file_actions_init(&mut fa) };
    if rc != 0 {
        return Err(Errno(rc));
    }
    rc = unsafe { posix_spawnattr_init(&mut attr) };
    if rc != 0 {
        unsafe { posix_spawn_file_actions_destroy(&mut fa) };
        return Err(Errno(rc));
    }
    for (to, from) in (0i32..).zip(cmd.stdio) {
        if rc != 0 {
            break;
        }
        rc = match from {
            Stdio::Inherit => unsafe { posix_spawn_file_actions_addinherit_np(&mut fa, to) },
            Stdio::Fd(fd) => unsafe { posix_spawn_file_actions_adddup2(&mut fa, fd, to) },
        };
    }
    if rc == 0
        && let Some(dir) = cmd.cwd
    {
        rc = unsafe { posix_spawn_file_actions_addchdir_np(&mut fa, dir.as_ptr()) };
    }
    let sigdefault: u32 = 1 << (SIGPIPE - 1);
    if rc == 0 {
        let flags = POSIX_SPAWN_CLOEXEC_DEFAULT | POSIX_SPAWN_SETSIGDEF;
        rc = unsafe { posix_spawnattr_setflags(&mut attr, flags) };
    }
    if rc == 0 {
        rc = unsafe { posix_spawnattr_setsigdefault(&mut attr, &sigdefault) };
    }
    let mut pid = 0i32;
    if rc == 0 {
        rc = unsafe {
            posix_spawnp(
                &mut pid,
                cmd.path.as_ptr(),
                &fa,
                &attr,
                cmd.argv.as_ptr(),
                cmd.envp.as_ptr(),
            )
        };
    }
    unsafe { posix_spawnattr_destroy(&mut attr) };
    unsafe { posix_spawn_file_actions_destroy(&mut fa) };
    if rc != 0 {
        return Err(Errno(rc));
    }
    Ok(pid)
}

/// The descriptor itself refuses to raise `SIGPIPE`.
pub(super) struct QuietPipe;

impl QuietPipe {
    #[inline]
    pub(super) fn new(fd: i32) -> QuietPipe {
        unsafe { syscall3(SYS_FCNTL, fd as i64, F_SETNOSIGPIPE, 1) };
        QuietPipe
    }
}
