//! The Linux ABI constants the runtime passes to its syscalls whose
//! values are the same on every architecture torajs targets (arm64 and
//! x86_64): the arch tables re-export these beside their own syscall
//! numbers and struct layouts.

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

/// `clock_gettime` clocks: the wall clock, the clock that is never set
/// back with it, and the clock counting from boot including suspend,
/// which `/proc/<pid>/stat` start times are measured on.
pub const CLOCK_REALTIME: i32 = 0;
pub const CLOCK_MONOTONIC: i32 = 1;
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

/// `open` flags (`asm-generic/fcntl.h`; arm64 and x86_64 take the
/// generic values for these).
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

/// `struct linux_dirent64`: `d_ino`@0 (u64), `d_off`@8 (i64),
/// `d_reclen`@16 (u16), `d_type`@18 (u8), `d_name`@19, NUL-terminated
/// inside the record. There is no name-length field.
pub const DIRENT_D_RECLEN_OFFSET: usize = 16;
pub const DIRENT_D_TYPE_OFFSET: usize = 18;
pub const DIRENT_D_NAME_OFFSET: usize = 19;

/// `d_type` of a subdirectory entry.
pub const DT_DIR: u8 = 4;
