//! The wrappers whose Linux form differs from the Darwin one: aarch64
//! Linux has only the `*at` path calls, `exit_group` for a process
//! exit, `getrandom` for entropy, a `getcwd` syscall in place of
//! `fcntl(F_GETPATH)`, and `getdents64` in place of `getdirentries64`.
//! Same names and contracts as the Darwin wrappers where the contract
//! carries over.

use super::{Errno, decode};
use crate::arch::{syscall1, syscall3, syscall6};
use crate::sysno::*;

/// `open(path, flags) -> Ok(fd) | Err(errno)`, relative paths against
/// the working directory. The mode argument is 0: only `O_CREAT` reads
/// it.
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string.
pub unsafe fn open(path: *const u8, flags: i32) -> Result<i32, Errno> {
    unsafe { open_mode(path, flags, 0) }
}

/// `open(path, flags, mode) -> Ok(fd) | Err(errno)`.
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string.
pub unsafe fn open_mode(path: *const u8, flags: i32, mode: i32) -> Result<i32, Errno> {
    let raw = unsafe {
        syscall6(
            SYS_OPENAT,
            AT_FDCWD as i64,
            path as i64,
            flags as i64,
            mode as i64,
            0,
            0,
        )
    };
    decode(raw).map(|fd| fd as i32)
}

/// `readlink(path, buf) -> Ok(len) | Err(errno)`; the target is not
/// NUL-terminated and a full buffer means truncation.
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string; `buf` must be
/// writable for `buf.len()` bytes.
pub unsafe fn readlink(path: *const u8, buf: &mut [u8]) -> Result<usize, Errno> {
    let raw = unsafe {
        syscall6(
            SYS_READLINKAT,
            AT_FDCWD as i64,
            path as i64,
            buf.as_mut_ptr() as i64,
            buf.len() as i64,
            0,
            0,
        )
    };
    decode(raw).map(|n| n as usize)
}

/// `unlink(path) -> Ok(()) | Err(errno)`.
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string.
pub unsafe fn unlink(path: *const u8) -> Result<(), Errno> {
    let raw = unsafe { syscall3(SYS_UNLINKAT, AT_FDCWD as i64, path as i64, 0) };
    decode(raw).map(|_| ())
}

/// `rmdir(path) -> Ok(()) | Err(errno)`.
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string.
pub unsafe fn rmdir(path: *const u8) -> Result<(), Errno> {
    let raw = unsafe {
        syscall3(
            SYS_UNLINKAT,
            AT_FDCWD as i64,
            path as i64,
            AT_REMOVEDIR as i64,
        )
    };
    decode(raw).map(|_| ())
}

/// `mkdir(path, mode) -> Ok(()) | Err(errno)`.
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string.
pub unsafe fn mkdir(path: *const u8, mode: i32) -> Result<(), Errno> {
    let raw = unsafe { syscall3(SYS_MKDIRAT, AT_FDCWD as i64, path as i64, mode as i64) };
    decode(raw).map(|_| ())
}

/// `stat(path).st_size -> Ok(size) | Err(errno)`, following symlinks.
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string.
pub unsafe fn stat_size(path: *const u8) -> Result<i64, Errno> {
    let mut buf = [0u8; STAT_BUF_SIZE];
    let raw = unsafe {
        syscall6(
            SYS_NEWFSTATAT,
            AT_FDCWD as i64,
            path as i64,
            buf.as_mut_ptr() as i64,
            0,
            0,
            0,
        )
    };
    decode(raw)?;
    let off = STAT_ST_SIZE_OFFSET;
    Ok(i64::from_ne_bytes(buf[off..off + 8].try_into().unwrap()))
}

/// `exit(code) -> !`: ends every thread of the process.
pub fn exit(code: i32) -> ! {
    unsafe { syscall1(SYS_EXIT_GROUP, code as i64) };
    loop {
        core::hint::spin_loop();
    }
}

/// `getentropy(buf)`: fill `buf` from the kernel CSPRNG. Requests over
/// 256 bytes fail with `EIO`, as `getentropy(3)` specifies; a request
/// the kernel answers short (a signal arrived) is continued.
///
/// # Safety
///
/// `buf` must point to at least `buf.len()` writable bytes.
pub unsafe fn getentropy(buf: &mut [u8]) -> Result<(), Errno> {
    if buf.len() > 256 {
        return Err(Errno(EIO));
    }
    let mut at = 0;
    while at < buf.len() {
        let rest = &mut buf[at..];
        let raw = unsafe {
            syscall3(
                SYS_GETRANDOM,
                rest.as_mut_ptr() as i64,
                rest.len() as i64,
                0,
            )
        };
        match decode(raw) {
            Ok(n) => at += n as usize,
            Err(Errno(EINTR)) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// `struct timeval` on 64-bit Linux: both fields `long`.
#[repr(C)]
struct Timeval {
    tv_sec: i64,
    tv_usec: i64,
}

/// `gettimeofday() -> Ok((tv_sec, tv_usec)) | Err(errno)`: wall-clock
/// time since the UNIX epoch. `tv_usec` is below 1,000,000, so the
/// narrowing to the Darwin wrapper's `i32` loses nothing.
pub fn gettimeofday() -> Result<(i64, i32), Errno> {
    let mut tv = Timeval {
        tv_sec: 0,
        tv_usec: 0,
    };
    let raw = unsafe { syscall3(SYS_GETTIMEOFDAY, &mut tv as *mut Timeval as i64, 0, 0) };
    decode(raw).map(|_| (tv.tv_sec, tv.tv_usec as i32))
}

/// `getcwd(buf) -> Ok(len) | Err(errno)`: the working directory as an
/// absolute path, NUL-terminated in `buf`; `len` counts the NUL.
/// `ERANGE` when `buf` is too short.
///
/// # Safety
///
/// `buf` must be writable for `buf.len()` bytes.
pub unsafe fn getcwd(buf: &mut [u8]) -> Result<usize, Errno> {
    let raw = unsafe { syscall3(SYS_GETCWD, buf.as_mut_ptr() as i64, buf.len() as i64, 0) };
    decode(raw).map(|n| n as usize)
}

/// `getdents64(fd, buf) -> Ok(bytes) | Err(errno)`: packed
/// `struct linux_dirent64` records, 0 at the end of the directory. The
/// position lives in the descriptor; each call continues where the last
/// one stopped.
///
/// # Safety
///
/// `fd` must be an open directory descriptor; `buf` must be writable
/// for `buf.len()` bytes.
pub unsafe fn getdents64(fd: i32, buf: &mut [u8]) -> Result<usize, Errno> {
    let raw = unsafe {
        syscall3(
            SYS_GETDENTS64,
            fd as i64,
            buf.as_mut_ptr() as i64,
            buf.len() as i64,
        )
    };
    decode(raw).map(|n| n as usize)
}
