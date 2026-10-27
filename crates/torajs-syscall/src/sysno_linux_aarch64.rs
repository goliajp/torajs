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
pub const SYS_MKDIRAT: u32 = 34;
pub const SYS_UNLINKAT: u32 = 35;
pub const SYS_OPENAT: u32 = 56;
pub const SYS_CLOSE: u32 = 57;
pub const SYS_GETDENTS64: u32 = 61;
pub const SYS_LSEEK: u32 = 62;
pub const SYS_READ: u32 = 63;
pub const SYS_WRITE: u32 = 64;
pub const SYS_READLINKAT: u32 = 78;
pub const SYS_NEWFSTATAT: u32 = 79;
pub const SYS_FSTAT: u32 = 80;
pub const SYS_EXIT_GROUP: u32 = 94;
pub const SYS_FUTEX: u32 = 98;
pub const SYS_CLOCK_GETTIME: u32 = 113;
pub const SYS_KILL: u32 = 129;
pub const SYS_GETTIMEOFDAY: u32 = 169;
pub const SYS_GETPID: u32 = 172;
pub const SYS_MUNMAP: u32 = 215;
pub const SYS_MMAP: u32 = 222;
pub const SYS_MADVISE: u32 = 233;
pub const SYS_PRLIMIT64: u32 = 261;
pub const SYS_GETRANDOM: u32 = 278;

/// Directory fd meaning "relative to the working directory" for the
/// `*at` calls.
pub const AT_FDCWD: i32 = -100;
/// `unlinkat` flag: remove a directory, as `rmdir` does.
pub const AT_REMOVEDIR: i32 = 0x200;

/// `futex` operations. The private flag says no other process maps the
/// word, which lets the kernel skip the shared-mapping lookup.
pub const FUTEX_WAIT: i32 = 0;
pub const FUTEX_WAKE: i32 = 1;
pub const FUTEX_PRIVATE_FLAG: i32 = 128;

/// `clock_gettime` clocks: the wall clock, and the clock counting from
/// boot including suspend, which `/proc/<pid>/stat` start times are
/// measured on.
pub const CLOCK_REALTIME: i32 = 0;
pub const CLOCK_BOOTTIME: i32 = 7;

/// Clock ticks per second in `/proc` times (`USER_HZ`), fixed by the
/// kernel ABI whatever the kernel's own tick rate.
pub const USER_HZ: u64 = 100;

pub const SIGABRT: i32 = 6;
pub const SIGKILL: i32 = 9;

pub const EINTR: i32 = 4;
pub const EIO: i32 = 5;

pub const STDIN_FD: i32 = 0;
pub const STDOUT_FD: i32 = 1;
pub const STDERR_FD: i32 = 2;

pub const PROT_NONE: i32 = 0x00;
pub const PROT_READ: i32 = 0x01;
pub const PROT_WRITE: i32 = 0x02;
pub const PROT_EXEC: i32 = 0x04;

pub const MAP_PRIVATE: i32 = 0x02;
pub const MAP_ANON: i32 = 0x20;

/// `madvise`: drop the pages now; the next touch reads zeros and the
/// resident set shrinks at once.
pub const MADV_DONTNEED: i32 = 4;

/// `open` flags (`asm-generic/fcntl.h`; arm64 takes the generic values
/// for these).
pub const O_RDONLY: i32 = 0;
pub const O_WRONLY: i32 = 1;
pub const O_RDWR: i32 = 2;
pub const O_CREAT: i32 = 0o100;
pub const O_TRUNC: i32 = 0o1000;
pub const O_APPEND: i32 = 0o2000;

pub const SEEK_SET: i32 = 0;
pub const SEEK_CUR: i32 = 1;
pub const SEEK_END: i32 = 2;

/// `mkdir` default mode — 0o777 pre-umask, matching
/// `std::fs::create_dir`.
pub const MKDIR_DEFAULT_MODE: i32 = 0o777;

/// `struct stat` (`asm-generic/stat.h`, 64-bit): 128 bytes, `st_size`
/// (`i64`) at 48.
pub const STAT_BUF_SIZE: usize = 128;
pub const STAT_ST_SIZE_OFFSET: usize = 48;

/// `struct linux_dirent64`: `d_ino`@0 (u64), `d_off`@8 (i64),
/// `d_reclen`@16 (u16), `d_type`@18 (u8), `d_name`@19, NUL-terminated
/// inside the record. There is no name-length field.
pub const DIRENT_D_RECLEN_OFFSET: usize = 16;
pub const DIRENT_D_TYPE_OFFSET: usize = 18;
pub const DIRENT_D_NAME_OFFSET: usize = 19;

/// `d_type` of a subdirectory entry.
pub const DT_DIR: u8 = 4;
