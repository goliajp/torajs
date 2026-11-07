//! `fs.access` / `fs.accessSync` / `fs.promises.access`, and the
//! errno naming every fs error object reads.
//!
//! The runtime answers the syscall's errno (0 on success) and names it;
//! the module source builds the error object itself (`code`, `errno`,
//! `syscall`, `path`, and the message `<CODE>: <text>, <syscall>
//! '<path>'`), so a failure is an ordinary `Error` a program can catch.
//! Codes and texts are libuv's (`uv_err_name` / `uv_strerror`), which
//! is what Node and Bun report; `errno` is the platform's own number,
//! negated, as theirs is.
//!
//! The path goes to the kernel whole: one too long fails there with
//! ENAMETOOLONG, never shortened first. A path holding a NUL never
//! reaches the kernel; Node refuses it as an invalid argument, and the
//! errno answer says so with [`PATH_HOLDS_NUL`].

use core::ffi::c_void;

use torajs_syscall::{Errno, access};

use crate::helpers::{str_alloc_with, str_to_utf8_bytes};

mod inspect;

/// What [`__torajs_fs_access_errno`] answers for a path holding a NUL,
/// below every errno.
pub const PATH_HOLDS_NUL: i64 = -1;

/// The errno numbers that differ between the two kernels torajs
/// targets; every other one named below is the same on both.
#[cfg(target_os = "macos")]
mod differ {
    pub const EAGAIN: i32 = 35;
    pub const ENAMETOOLONG: i32 = 63;
    pub const ENOTEMPTY: i32 = 66;
    pub const ELOOP: i32 = 62;
}
#[cfg(target_os = "linux")]
mod differ {
    pub const EAGAIN: i32 = 11;
    pub const ENAMETOOLONG: i32 = 36;
    pub const ENOTEMPTY: i32 = 39;
    pub const ELOOP: i32 = 40;
}
use differ::{EAGAIN, ELOOP, ENAMETOOLONG, ENOTEMPTY};

/// libuv's name and description of `errno`; an errno it does not
/// name reads as its `UNKNOWN`.
pub(crate) fn errno_name(errno: Errno) -> (&'static str, &'static str) {
    match errno.0 {
        1 => ("EPERM", "operation not permitted"),
        2 => ("ENOENT", "no such file or directory"),
        4 => ("EINTR", "interrupted system call"),
        5 => ("EIO", "i/o error"),
        7 => ("E2BIG", "argument list too long"),
        9 => ("EBADF", "bad file descriptor"),
        12 => ("ENOMEM", "not enough memory"),
        13 => ("EACCES", "permission denied"),
        14 => ("EFAULT", "bad address in system call argument"),
        16 => ("EBUSY", "resource busy or locked"),
        17 => ("EEXIST", "file already exists"),
        18 => ("EXDEV", "cross-device link not permitted"),
        20 => ("ENOTDIR", "not a directory"),
        21 => ("EISDIR", "illegal operation on a directory"),
        22 => ("EINVAL", "invalid argument"),
        23 => ("ENFILE", "file table overflow"),
        24 => ("EMFILE", "too many open files"),
        26 => ("ETXTBSY", "text file is busy"),
        28 => ("ENOSPC", "no space left on device"),
        30 => ("EROFS", "read-only file system"),
        EAGAIN => ("EAGAIN", "resource temporarily unavailable"),
        ENAMETOOLONG => ("ENAMETOOLONG", "name too long"),
        ENOTEMPTY => ("ENOTEMPTY", "directory not empty"),
        ELOOP => ("ELOOP", "too many symbolic links encountered"),
        _ => ("UNKNOWN", "unknown error"),
    }
}

/// `access(path, mode)` on a path's UTF-8 bytes, any length; `None`
/// when the path holds a NUL.
fn access_path(path: &[u8], mode: i64) -> Option<Result<(), Errno>> {
    if path.contains(&0) {
        return None;
    }
    let mut c = Vec::with_capacity(path.len() + 1);
    c.extend_from_slice(path);
    c.push(0);
    // SAFETY: `c` ends in its only NUL
    Some(unsafe { access(c.as_ptr(), mode as i32) })
}

/// `access(path, mode)`: 0 when the caller may reach `path` in `mode`,
/// the positive errno when not, [`PATH_HOLDS_NUL`] when `path` holds a
/// NUL.
///
/// # Safety
/// `path_str` is a live `*const Str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_fs_access_errno(path_str: *const c_void, mode: i64) -> i64 {
    let path = unsafe { str_to_utf8_bytes(path_str as *const u8) };
    match access_path(&path, mode) {
        None => PATH_HOLDS_NUL,
        Some(r) => r.map_or_else(|e| e.0 as i64, |()| 0),
    }
}

/// The libuv code of `errno` (`"ENOENT"`), a fresh Str.
///
/// # Safety
/// Takes no pointer arguments; the Str allocator must be linked.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_fs_errno_code(errno: i64) -> *mut c_void {
    let (code, _) = errno_name(Errno(errno as i32));
    unsafe { str_alloc_with(code.as_bytes()) as *mut c_void }
}

/// The libuv description of `errno` (`"no such file or directory"`),
/// a fresh Str.
///
/// # Safety
/// Takes no pointer arguments; the Str allocator must be linked.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_fs_errno_text(errno: i64) -> *mut c_void {
    let (_, text) = errno_name(Errno(errno as i32));
    unsafe { str_alloc_with(text.as_bytes()) as *mut c_void }
}

/// The C runtime's numbers, which the Windows runtime reports.
#[cfg(target_os = "windows")]
mod differ {
    pub const EAGAIN: i32 = 11;
    pub const ENAMETOOLONG: i32 = 38;
    pub const ENOTEMPTY: i32 = 41;
    pub const ELOOP: i32 = 114;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn errno_of(p: &str) -> Errno {
        access_path(p.as_bytes(), 0).unwrap().unwrap_err()
    }

    #[test]
    fn a_present_path_is_reachable_and_a_missing_one_names_enoent() {
        assert_eq!(access_path(b"/", 0), Some(Ok(())));
        let e = errno_of("/__torajs_fs_no_such_path__");
        assert_eq!(errno_name(e), ("ENOENT", "no such file or directory"));
    }

    #[test]
    fn a_path_holding_a_nul_never_reaches_the_kernel() {
        assert_eq!(access_path(b"/\0junk", 0), None);
        assert_eq!(access_path(b"/tmp\0", 0), None);
    }

    #[test]
    fn a_path_past_the_kernel_limit_is_not_shortened() {
        // the first 4095 bytes alone name "/" padded with slashes, a
        // path that exists: shortening it would answer success
        let long = format!("{}a", "/".repeat(5000));
        assert_eq!(errno_name(errno_of(&long)).0, "ENAMETOOLONG");
    }

    #[test]
    fn a_symlink_cycle_names_eloop() {
        let base = std::env::temp_dir().join(format!("torajs-fs-loop-{}", std::process::id()));
        let (a, b) = (base.with_extension("a"), base.with_extension("b"));
        std::os::unix::fs::symlink(&b, &a).unwrap();
        std::os::unix::fs::symlink(&a, &b).unwrap();
        let e = errno_of(a.to_str().unwrap());
        std::fs::remove_file(&a).unwrap();
        std::fs::remove_file(&b).unwrap();
        assert_eq!(errno_name(e).0, "ELOOP");
    }

    #[test]
    fn a_path_through_a_file_names_enotdir() {
        let dir = std::env::temp_dir().join(format!("torajs-fs-access-{}", std::process::id()));
        std::fs::write(&dir, b"x").unwrap();
        let below = format!("{}/x", dir.display());
        let e = errno_of(&below);
        std::fs::remove_file(&dir).unwrap();
        assert_eq!(errno_name(e).0, "ENOTDIR");
    }

    #[test]
    fn an_errno_libuv_does_not_name_reads_as_unknown() {
        assert_eq!(errno_name(Errno(9999)), ("UNKNOWN", "unknown error"));
        assert_eq!(errno_name(Errno(ELOOP)).0, "ELOOP");
    }
}
