//! The numbers the runtime passes through the POSIX-shaped calls on
//! Windows. There is no syscall table: every call goes through
//! kernel32. What stays is the descriptor numbers of the standard
//! streams, the `open` flags and the `errno` values, each spelled as
//! the Microsoft C runtime spells them (`<fcntl.h>`, `<errno.h>`), so
//! a value a program sees is the platform's own.

pub const STDIN_FD: i32 = 0;
pub const STDOUT_FD: i32 = 1;
pub const STDERR_FD: i32 = 2;

/// `_O_*` in the C runtime's `<fcntl.h>`.
pub const O_RDONLY: i32 = 0x0000;
pub const O_WRONLY: i32 = 0x0001;
pub const O_RDWR: i32 = 0x0002;
pub const O_APPEND: i32 = 0x0008;
pub const O_CREAT: i32 = 0x0100;
pub const O_TRUNC: i32 = 0x0200;

/// The mode `mkdir` is passed for `std::fs::create_dir` parity; Windows
/// has no permission bits to give it.
pub const MKDIR_DEFAULT_MODE: i32 = 0o777;

/// `madvise` advice on Windows is the `VirtualAlloc` allocation type
/// applied to the range: `MEM_RESET` keeps the pages mapped and lets
/// their contents go.
pub const MEM_RESET: i32 = 0x0008_0000;

/// `errno` values in the C runtime's `<errno.h>`.
pub const EPERM: i32 = 1;
pub const ENOENT: i32 = 2;
pub const EINTR: i32 = 4;
pub const EIO: i32 = 5;
pub const E2BIG: i32 = 7;
pub const ENOEXEC: i32 = 8;
pub const EBADF: i32 = 9;
pub const ECHILD: i32 = 10;
pub const EAGAIN: i32 = 11;
pub const ENOMEM: i32 = 12;
pub const EACCES: i32 = 13;
pub const EEXIST: i32 = 17;
pub const EXDEV: i32 = 18;
pub const ENOTDIR: i32 = 20;
pub const EINVAL: i32 = 22;
pub const EMFILE: i32 = 24;
pub const ENOSPC: i32 = 28;
pub const EPIPE: i32 = 32;
pub const ENAMETOOLONG: i32 = 38;
pub const ENOSYS: i32 = 40;
pub const ENOTEMPTY: i32 = 41;
pub const ELOOP: i32 = 114;
