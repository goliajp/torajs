//! aarch64 Linux syscall numbers and the ABI constants the runtime
//! passes to them.
//!
//! aarch64 uses the generic table (`include/uapi/asm-generic/unistd.h`):
//! there is no `open`, `stat`, `unlink`, `mkdir`, `rmdir` or `readlink`,
//! only their `*at` forms taking a directory fd, and no `getdirentries`,
//! only `getdents64`. Struct layouts are the generic 64-bit ones
//! (`asm-generic/stat.h`, `linux/dirent.h`).
//!
//! `exit` (93) ends only the calling thread; a process exit is
//! `exit_group`, so the table has no `SYS_EXIT` for a caller to reach
//! for by habit.

pub const SYS_GETCWD: u32 = 17;
pub const SYS_DUP3: u32 = 24;
pub const SYS_FCNTL: u32 = 25;
pub const SYS_MKDIRAT: u32 = 34;
pub const SYS_FACCESSAT: u32 = 48;
pub const SYS_UNLINKAT: u32 = 35;
pub const SYS_CHDIR: u32 = 49;
pub const SYS_OPENAT: u32 = 56;
pub const SYS_CLOSE: u32 = 57;
pub const SYS_PIPE2: u32 = 59;
pub const SYS_GETDENTS64: u32 = 61;
pub const SYS_LSEEK: u32 = 62;
pub const SYS_READ: u32 = 63;
pub const SYS_WRITE: u32 = 64;
pub const SYS_PPOLL: u32 = 73;
pub const SYS_READLINKAT: u32 = 78;
pub const SYS_NEWFSTATAT: u32 = 79;
pub const SYS_FSTAT: u32 = 80;
pub const SYS_EXIT_GROUP: u32 = 94;
pub const SYS_FUTEX: u32 = 98;
pub const SYS_CLOCK_GETTIME: u32 = 113;
pub const SYS_SCHED_GETAFFINITY: u32 = 123;
pub const SYS_KILL: u32 = 129;
pub const SYS_RT_SIGACTION: u32 = 134;
pub const SYS_RT_SIGPROCMASK: u32 = 135;
pub const SYS_RT_SIGPENDING: u32 = 136;
pub const SYS_RT_SIGTIMEDWAIT: u32 = 137;
pub const SYS_UNAME: u32 = 160;
pub const SYS_GETTIMEOFDAY: u32 = 169;
pub const SYS_GETPID: u32 = 172;
pub const SYS_GETEUID: u32 = 175;
pub const SYS_GETEGID: u32 = 177;
pub const SYS_SOCKET: u32 = 198;
pub const SYS_BIND: u32 = 200;
pub const SYS_LISTEN: u32 = 201;
pub const SYS_CONNECT: u32 = 203;
pub const SYS_GETSOCKNAME: u32 = 204;
pub const SYS_GETPEERNAME: u32 = 205;
pub const SYS_SENDTO: u32 = 206;
pub const SYS_SETSOCKOPT: u32 = 208;
pub const SYS_GETSOCKOPT: u32 = 209;
pub const SYS_SHUTDOWN: u32 = 210;
pub const SYS_MUNMAP: u32 = 215;
pub const SYS_CLONE: u32 = 220;
pub const SYS_EXECVE: u32 = 221;
pub const SYS_MMAP: u32 = 222;
pub const SYS_MADVISE: u32 = 233;
pub const SYS_ACCEPT4: u32 = 242;
pub const SYS_WAIT4: u32 = 260;
pub const SYS_PRLIMIT64: u32 = 261;
pub const SYS_GETRANDOM: u32 = 278;
pub const SYS_CLOSE_RANGE: u32 = 436;

pub use crate::sysno_linux_common::*;

/// `struct stat` (`asm-generic/stat.h`, 64-bit): 128 bytes, `st_size`
/// (`i64`) at 48, `st_mode` (`u32`) at 16.
pub const STAT_BUF_SIZE: usize = 128;
pub const STAT_ST_SIZE_OFFSET: usize = 48;
pub const STAT_ST_MODE_OFFSET: usize = 16;
