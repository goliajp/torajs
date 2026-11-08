//! The Linux half of [`super`]: raw system calls only, as the static
//! target links no libc. The child is a `clone(CLONE_VM | CLONE_VFORK)`
//! on a stack of its own: it shares the parent's memory, so it makes
//! nothing but raw system calls before `execve`, and the parent stays
//! suspended until the child has called `execve` or exited. An error
//! the child meets before its program starts goes back through a pipe
//! that `execve` closes, which also holds where `CLONE_VM` is not
//! honoured and the child is a copy (qemu's user mode runs a vfork as
//! a fork).

use core::ffi::{CStr, c_char};
use core::mem::MaybeUninit;

use super::{Command, PollFd, Stdio};
use crate::Errno;
use crate::arch::{syscall3, syscall6, syscall6_raw};
use crate::safe::{decode, open};
use crate::sysno::*;

pub(super) const EAGAIN: i32 = 11;
pub(super) const ELOOP: i32 = 40;
pub(super) const ENAMETOOLONG: i32 = 36;
const EINTR: i64 = 4;

const F_SETFD: i64 = 2;
const F_DUPFD_CLOEXEC: i64 = 1030;
const F_GETFL: i64 = 3;
const F_SETFL: i64 = 4;
const O_NONBLOCK: i64 = 0o4000;
const O_CLOEXEC: i32 = 0o2000000;
const X_OK: i64 = 1;
const CLONE_VM: i64 = 0x100;
const CLONE_VFORK: i64 = 0x4000;
const SIGCHLD: i64 = 17;
const SIGPIPE: i64 = 13;
const SIGPIPE_BIT: u64 = 1 << (SIGPIPE - 1);
const SIG_BLOCK: i64 = 0;
const SIG_SETMASK: i64 = 2;
/// The kernel's `sigset_t`: one bit per signal, 64 of them.
const SIGSET_SIZE: i64 = 8;

/// Signal names by number (`asm-generic/signal.h`, also x86_64's); 0
/// names none.
pub(super) const SIGNALS: [&str; 32] = [
    "",
    "SIGHUP",
    "SIGINT",
    "SIGQUIT",
    "SIGILL",
    "SIGTRAP",
    "SIGABRT",
    "SIGBUS",
    "SIGFPE",
    "SIGKILL",
    "SIGUSR1",
    "SIGSEGV",
    "SIGUSR2",
    "SIGPIPE",
    "SIGALRM",
    "SIGTERM",
    "SIGSTKFLT",
    "SIGCHLD",
    "SIGCONT",
    "SIGSTOP",
    "SIGTSTP",
    "SIGTTIN",
    "SIGTTOU",
    "SIGURG",
    "SIGXCPU",
    "SIGXFSZ",
    "SIGVTALRM",
    "SIGPROF",
    "SIGWINCH",
    "SIGIO",
    "SIGPWR",
    "SIGSYS",
];

#[inline]
pub(super) fn pipe() -> Result<[i32; 2], Errno> {
    let mut fds = [-1i32; 2];
    let raw = unsafe { syscall3(SYS_PIPE2, fds.as_mut_ptr() as i64, O_CLOEXEC as i64, 0) };
    decode(raw)?;
    let rd = above_stdio(fds[0]).inspect_err(|_| {
        let _ = crate::close(fds[1]);
    })?;
    let wr = above_stdio(fds[1]).inspect_err(|_| {
        let _ = crate::close(rd);
    })?;
    Ok([rd, wr])
}

#[inline]
pub(super) fn dev_null() -> Result<i32, Errno> {
    above_stdio(unsafe { open(c"/dev/null".as_ptr().cast(), O_RDWR | O_CLOEXEC) }?)
}

/// `fd` itself from 3 up; below that, moved to the lowest free number
/// from 3 up, still closed on exec. A process started with a standard
/// stream closed hands that number to its next open, and the child's
/// `dup3` onto streams 0 to 2 would overwrite such a descriptor before
/// reading it, or its `close_range` close it.
#[inline]
fn above_stdio(fd: i32) -> Result<i32, Errno> {
    if fd >= 3 {
        return Ok(fd);
    }
    let moved = decode(unsafe { syscall3(SYS_FCNTL, fd as i64, F_DUPFD_CLOEXEC, 3) });
    let _ = crate::close(fd);
    moved.map(|fd| fd as i32)
}

#[inline]
pub(super) fn set_nonblocking(fd: i32) -> Result<(), Errno> {
    let flags = decode(unsafe { syscall3(SYS_FCNTL, fd as i64, F_GETFL, 0) })?;
    decode(unsafe { syscall3(SYS_FCNTL, fd as i64, F_SETFL, flags | O_NONBLOCK) }).map(|_| ())
}

/// `ppoll` with no signal mask: aarch64 has no `poll`. A negative
/// limit passes no `timespec`, which is no limit.
#[inline]
pub(super) fn poll(fds: &mut [PollFd], timeout_ms: i32) -> Result<usize, Errno> {
    let mut limit = [
        (timeout_ms / 1000) as i64,
        (timeout_ms % 1000) as i64 * 1_000_000,
    ];
    let limit_ptr = if timeout_ms < 0 {
        0
    } else {
        limit.as_mut_ptr() as i64
    };
    loop {
        let raw = unsafe {
            syscall6(
                SYS_PPOLL,
                fds.as_mut_ptr() as i64,
                fds.len() as i64,
                limit_ptr,
                0,
                0,
                0,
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
    let raw = unsafe {
        syscall6(
            SYS_FACCESSAT,
            AT_FDCWD as i64,
            path.as_ptr() as i64,
            X_OK,
            0,
            0,
            0,
        )
    };
    raw == 0
}

#[inline]
pub(super) fn stat_mode(path: &CStr) -> Result<u32, Errno> {
    let mut buf = [0u8; STAT_BUF_SIZE];
    let raw = unsafe {
        syscall6(
            SYS_NEWFSTATAT,
            AT_FDCWD as i64,
            path.as_ptr() as i64,
            buf.as_mut_ptr() as i64,
            0,
            0,
            0,
        )
    };
    decode(raw)?;
    let at = STAT_ST_MODE_OFFSET;
    Ok(u32::from_ne_bytes(buf[at..at + 4].try_into().unwrap()))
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

/// What the child reads, from the parent's memory, before `execve`.
#[repr(C)]
struct Child {
    path: *const c_char,
    argv: *const *const c_char,
    envp: *const *const c_char,
    /// Null keeps the parent's directory.
    cwd: *const c_char,
    /// The descriptor for stream 0, 1 and 2; -1 inherits it.
    stdio: [i32; 3],
    /// The write end of the error pipe.
    report: i32,
    /// The signal mask the parent had before it blocked every signal.
    mask: u64,
}

/// The child's stack. The child's own frames are small: its code
/// makes system calls and calls nothing else.
#[repr(C, align(16))]
struct ChildStack([u8; 16 * 1024]);

/// Every signal is blocked around the `clone`, so no handler of the
/// parent runs on the child's stack while the two share memory; the
/// child puts the parent's mask back just before `execve`.
#[inline]
pub(super) unsafe fn spawn(cmd: &Command<'_>) -> Result<i32, Errno> {
    let [report_rd, report_wr] = pipe()?;
    let stdio = cmd.stdio.map(|s| match s {
        Stdio::Inherit => -1,
        Stdio::Fd(fd) => fd,
    });
    let mut child = Child {
        path: cmd.path.as_ptr(),
        argv: cmd.argv.as_ptr(),
        envp: cmd.envp.as_ptr(),
        cwd: cmd.cwd.map_or(core::ptr::null(), CStr::as_ptr),
        stdio,
        report: report_wr,
        mask: 0,
    };
    let all: u64 = !0;
    let mut stack = MaybeUninit::<ChildStack>::uninit();
    let top = stack.as_mut_ptr() as usize + core::mem::size_of::<ChildStack>();
    unsafe {
        sigprocmask(SIG_SETMASK, &all, &mut child.mask);
        let raw = clone_vfork(top, &child);
        sigprocmask(SIG_SETMASK, &child.mask, core::ptr::null_mut());
        let _ = crate::close(report_wr);
        let pid = match decode(raw) {
            Ok(pid) => pid as i32,
            Err(e) => {
                let _ = crate::close(report_rd);
                return Err(e);
            }
        };
        let mut errno = [0u8; 4];
        let got = loop {
            match crate::read(report_rd, &mut errno) {
                Err(Errno(4)) => continue,
                got => break got,
            }
        };
        let _ = crate::close(report_rd);
        if got == Ok(4) {
            let _ = wait4(pid);
            return Err(Errno(i32::from_ne_bytes(errno)));
        }
        Ok(pid)
    }
}

#[inline]
unsafe fn sigprocmask(how: i64, set: *const u64, old: *mut u64) {
    unsafe {
        syscall6_raw(
            SYS_RT_SIGPROCMASK,
            how,
            set as i64,
            old as i64,
            SIGSET_SIZE,
            0,
            0,
        )
    };
}

/// `clone(CLONE_VM | CLONE_VFORK | SIGCHLD)` with the child on
/// `stack_top`, entering [`child_main`]: the child's pid in the
/// parent. The child never comes back into this function. x86_64
/// takes `flags, stack, parent_tid, child_tid, tls` in `rdi, rsi, rdx,
/// r10, r8`; the entry and its argument ride in `r12` / `r13`, which
/// `syscall` leaves alone. The stack is 16-aligned, so the `call`
/// leaves it as a function entry expects.
#[cfg(target_arch = "x86_64")]
#[inline]
unsafe fn clone_vfork(stack_top: usize, child: *const Child) -> i64 {
    let entry: unsafe extern "C" fn(*const Child) -> ! = child_main;
    let ret: i64;
    unsafe {
        core::arch::asm!(
            "syscall",
            "test rax, rax",
            "jnz 2f",
            "mov rdi, r13",
            "call r12",
            "ud2",
            "2:",
            inlateout("rax") SYS_CLONE as i64 => ret,
            in("rdi") CLONE_VM | CLONE_VFORK | SIGCHLD,
            in("rsi") stack_top,
            in("rdx") 0i64,
            in("r10") 0i64,
            in("r8") 0i64,
            in("r12") entry as usize,
            in("r13") child,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack),
        );
    }
    ret
}

/// aarch64 takes `flags, stack, parent_tid, tls, child_tid` in `x0`
/// to `x4` (the order differs from x86_64's); the entry and its
/// argument ride in `x9` / `x10`, which `svc` leaves alone.
#[cfg(target_arch = "aarch64")]
#[inline]
unsafe fn clone_vfork(stack_top: usize, child: *const Child) -> i64 {
    let entry: unsafe extern "C" fn(*const Child) -> ! = child_main;
    let ret: i64;
    unsafe {
        core::arch::asm!(
            "svc #0",
            "cbnz x0, 2f",
            "mov x0, x10",
            "blr x9",
            "brk #1",
            "2:",
            in("x8") SYS_CLONE as i64,
            inlateout("x0") CLONE_VM | CLONE_VFORK | SIGCHLD => ret,
            in("x1") stack_top,
            in("x2") 0i64,
            in("x3") 0i64,
            in("x4") 0i64,
            in("x9") entry as usize,
            in("x10") child,
            options(nostack),
        );
    }
    ret
}

/// The child, from `clone` to `execve`: streams, directory, `SIGPIPE`
/// at its default action, the parent's signal mask, every other
/// descriptor but the error pipe closed. Raw system calls only: the
/// memory is the parent's, and so would be any lock a library call
/// took. A stream descriptor already at its number only loses its
/// close-on-exec flag.
#[inline(never)]
unsafe extern "C" fn child_main(child: *const Child) -> ! {
    let c = unsafe { &*child };
    for (to, fd) in (0i64..).zip(c.stdio) {
        if fd < 0 {
            continue;
        }
        let raw = if fd as i64 == to {
            unsafe { syscall6_raw(SYS_FCNTL, to, F_SETFD, 0, 0, 0, 0) }
        } else {
            unsafe { syscall6_raw(SYS_DUP3, fd as i64, to, 0, 0, 0, 0) }
        };
        if raw < 0 {
            unsafe { child_fail(c.report, raw) }
        }
    }
    if !c.cwd.is_null() {
        let raw = unsafe { syscall6_raw(SYS_CHDIR, c.cwd as i64, 0, 0, 0, 0, 0) };
        if raw < 0 {
            unsafe { child_fail(c.report, raw) }
        }
    }
    // `struct sigaction` all zero: `SIG_DFL`, no flags, empty mask
    let default_action = [0u64; 4];
    unsafe {
        syscall6_raw(
            SYS_RT_SIGACTION,
            SIGPIPE,
            default_action.as_ptr() as i64,
            0,
            SIGSET_SIZE,
            0,
            0,
        );
        sigprocmask(SIG_SETMASK, &c.mask, core::ptr::null_mut());
        // best effort: a kernel before 5.9 has no `close_range`, and
        // every descriptor the runtime opens is closed on exec anyway
        let report = c.report as i64;
        if report > 3 {
            syscall6_raw(SYS_CLOSE_RANGE, 3, report - 1, 0, 0, 0, 0);
        }
        syscall6_raw(SYS_CLOSE_RANGE, report + 1, u32::MAX as i64, 0, 0, 0, 0);
        let raw = syscall6_raw(
            SYS_EXECVE,
            c.path as i64,
            c.argv as i64,
            c.envp as i64,
            0,
            0,
            0,
        );
        child_fail(c.report, raw)
    }
}

/// Tell the parent `-raw` and end the child.
#[inline(always)]
unsafe fn child_fail(report: i32, raw: i64) -> ! {
    let errno = (-raw as i32).to_ne_bytes();
    unsafe {
        syscall6_raw(SYS_WRITE, report as i64, errno.as_ptr() as i64, 4, 0, 0, 0);
    }
    loop {
        unsafe { syscall6_raw(SYS_EXIT_GROUP, 127, 0, 0, 0, 0, 0) };
    }
}

/// `SIGPIPE` blocked on the calling thread; on drop the one a failed
/// write left pending is taken back and the mask restored.
pub(super) struct QuietPipe {
    old: u64,
}

impl QuietPipe {
    #[inline]
    pub(super) fn new(_fd: i32) -> QuietPipe {
        let mut old = 0u64;
        unsafe { sigprocmask(SIG_BLOCK, &SIGPIPE_BIT, &mut old) };
        QuietPipe { old }
    }
}

impl Drop for QuietPipe {
    #[inline]
    fn drop(&mut self) {
        if self.old & SIGPIPE_BIT == 0 {
            let mut pending = 0u64;
            unsafe {
                syscall6(
                    SYS_RT_SIGPENDING,
                    &mut pending as *mut u64 as i64,
                    SIGSET_SIZE,
                    0,
                    0,
                    0,
                    0,
                )
            };
            if pending & SIGPIPE_BIT != 0 {
                let no_wait = [0i64; 2];
                unsafe {
                    syscall6(
                        SYS_RT_SIGTIMEDWAIT,
                        &SIGPIPE_BIT as *const u64 as i64,
                        0,
                        no_wait.as_ptr() as i64,
                        SIGSET_SIZE,
                        0,
                        0,
                    )
                };
            }
        }
        unsafe { sigprocmask(SIG_SETMASK, &self.old, core::ptr::null_mut()) };
    }
}
