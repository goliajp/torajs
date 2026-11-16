//! x86_64 Linux syscall numbers and the ABI constants the runtime
//! passes to them.
//!
//! Numbers are the x86_64 table (`arch/x86/entry/syscalls/syscall_64.tbl`,
//! `asm/unistd_64.h`). x86_64 still has `open`, `stat`, `unlink`, `mkdir`,
//! `rmdir` and `readlink`, but the wrappers use the `*at` forms the
//! generic table forces on aarch64, so both arches share one wrapper set
//! and this table carries only the numbers those wrappers reach.
//!
//! `exit` (60) ends only the calling thread; a process exit is
//! `exit_group`, so the table has no `SYS_EXIT` for a caller to reach
//! for by habit.

pub const SYS_READ: u32 = 0;
pub const SYS_WRITE: u32 = 1;
pub const SYS_CLOSE: u32 = 3;
pub const SYS_FSTAT: u32 = 5;
pub const SYS_LSEEK: u32 = 8;
pub const SYS_MMAP: u32 = 9;
pub const SYS_MUNMAP: u32 = 11;
pub const SYS_RT_SIGACTION: u32 = 13;
pub const SYS_RT_SIGPROCMASK: u32 = 14;
pub const SYS_MADVISE: u32 = 28;
pub const SYS_GETPID: u32 = 39;
pub const SYS_SOCKET: u32 = 41;
pub const SYS_CONNECT: u32 = 42;
pub const SYS_SENDTO: u32 = 44;
pub const SYS_SHUTDOWN: u32 = 48;
pub const SYS_BIND: u32 = 49;
pub const SYS_LISTEN: u32 = 50;
pub const SYS_GETSOCKNAME: u32 = 51;
pub const SYS_GETPEERNAME: u32 = 52;
pub const SYS_SETSOCKOPT: u32 = 54;
pub const SYS_GETSOCKOPT: u32 = 55;
pub const SYS_CLONE: u32 = 56;
pub const SYS_EXECVE: u32 = 59;
pub const SYS_WAIT4: u32 = 61;
pub const SYS_KILL: u32 = 62;
pub const SYS_UNAME: u32 = 63;
pub const SYS_FCNTL: u32 = 72;
pub const SYS_GETCWD: u32 = 79;
pub const SYS_CHDIR: u32 = 80;
pub const SYS_GETTIMEOFDAY: u32 = 96;
pub const SYS_GETEUID: u32 = 107;
pub const SYS_GETEGID: u32 = 108;
pub const SYS_RT_SIGPENDING: u32 = 127;
pub const SYS_RT_SIGTIMEDWAIT: u32 = 128;
pub const SYS_ARCH_PRCTL: u32 = 158;
pub const SYS_FUTEX: u32 = 202;
pub const SYS_SCHED_GETAFFINITY: u32 = 204;
pub const SYS_GETDENTS64: u32 = 217;
pub const SYS_CLOCK_GETTIME: u32 = 228;
pub const SYS_EXIT_GROUP: u32 = 231;
pub const SYS_OPENAT: u32 = 257;
pub const SYS_MKDIRAT: u32 = 258;
pub const SYS_NEWFSTATAT: u32 = 262;
pub const SYS_UNLINKAT: u32 = 263;
pub const SYS_FACCESSAT: u32 = 269;
pub const SYS_READLINKAT: u32 = 267;
pub const SYS_PPOLL: u32 = 271;
pub const SYS_ACCEPT4: u32 = 288;
pub const SYS_DUP3: u32 = 292;
pub const SYS_PIPE2: u32 = 293;
pub const SYS_PRLIMIT64: u32 = 302;
pub const SYS_GETRANDOM: u32 = 318;
pub const SYS_CLOSE_RANGE: u32 = 436;

pub use crate::sysno_linux_common::*;

/// `arch_prctl` code that sets the `fs` base.
pub const ARCH_SET_FS: i32 = 0x1002;

/// `struct stat` (`arch/x86/include/uapi/asm/stat.h`, x86_64): 144
/// bytes, `st_size` (`i64`) at 48, `st_mode` (`u32`) at 24, after the
/// 8-byte `st_nlink`. Wider than the generic layout: three trailing
/// reserved words and 8-byte `st_nlink`.
pub const STAT_BUF_SIZE: usize = 144;
pub const STAT_ST_SIZE_OFFSET: usize = 48;
pub const STAT_ST_MODE_OFFSET: usize = 24;
