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

/// `access(path, mode) -> Ok(()) | Err(errno)`, as `faccessat` against
/// the working directory with no flags.
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string.
pub unsafe fn access(path: *const u8, mode: i32) -> Result<(), Errno> {
    let raw = unsafe { syscall3(SYS_FACCESSAT, AT_FDCWD as i64, path as i64, mode as i64) };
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

/// Each test enters the kernel through one table entry and checks an
/// answer only that syscall gives, so a wrong number in the table fails
/// here rather than in a runtime crate.
#[cfg(test)]
mod tests {
    use crate::arch::{syscall3, syscall6};
    use crate::safe::*;

    const EAGAIN: i64 = 11;
    const ENOMEM: i32 = 12;

    #[test]
    fn getpid_matches_std() {
        assert_eq!(getpid() as u32, std::process::id());
    }

    #[test]
    fn kill_signal_zero_probes_this_process() {
        assert_eq!(unsafe { syscall3(SYS_KILL, getpid() as i64, 0, 0) }, 0);
    }

    /// A touched page dropped with `MADV_DONTNEED` reads back as zero;
    /// an unmapped range is refused.
    #[test]
    fn madvise_dontneed_zeroes_the_page() {
        let len = 4096;
        let p = mmap_anon_rw(len).expect("mmap");
        unsafe {
            *p = 0x11;
            madvise(p, len, MADV_DONTNEED).expect("madvise");
            assert_eq!(*p, 0);
            munmap(p, len).expect("munmap");
            // not `p` again: once unmapped, another test thread's mmap may
            // take that page before the call. the second-highest page sits
            // above the user address space, so no thread can ever map it,
            // and its end does not wrap (the top page fails with EINVAL on
            // the range check instead of ENOMEM on the missing mapping)
            let unmapped = ((usize::MAX & !(len - 1)) - len) as *mut u8;
            assert_eq!(madvise(unmapped, len, MADV_DONTNEED), Err(Errno(ENOMEM)));
        }
    }

    #[test]
    fn futex_wake_and_mismatched_wait() {
        let word = 7u32;
        let addr = &word as *const u32 as i64;
        let wake = FUTEX_WAKE | FUTEX_PRIVATE_FLAG;
        assert_eq!(
            unsafe { syscall6(SYS_FUTEX, addr, wake as i64, 1, 0, 0, 0) },
            0
        );
        // the word is not the expected value, so the wait returns at once
        let wait = FUTEX_WAIT | FUTEX_PRIVATE_FLAG;
        let r = unsafe { syscall6(SYS_FUTEX, addr, wait as i64, 8, 0, 0, 0) };
        assert_eq!(r, -EAGAIN);
    }

    #[test]
    fn clock_gettime_agrees_with_gettimeofday() {
        let mut ts = [0i64; 2];
        let r = unsafe {
            syscall3(
                SYS_CLOCK_GETTIME,
                CLOCK_REALTIME as i64,
                ts.as_mut_ptr() as i64,
                0,
            )
        };
        assert_eq!(r, 0);
        let (sec, _) = gettimeofday().expect("gettimeofday");
        assert!((sec - ts[0]).abs() <= 1, "{sec} vs {}", ts[0]);
        assert!((0..1_000_000_000).contains(&ts[1]));
        let r = unsafe {
            syscall3(
                SYS_CLOCK_GETTIME,
                CLOCK_BOOTTIME as i64,
                ts.as_mut_ptr() as i64,
                0,
            )
        };
        assert_eq!(r, 0);
        assert!(ts[0] > 0 || ts[1] > 0);
    }

    #[test]
    fn getcwd_matches_std() {
        let mut buf = [0u8; 4096];
        let n = unsafe { getcwd(&mut buf) }.expect("getcwd");
        let cwd = std::env::current_dir().unwrap();
        assert_eq!(&buf[..n - 1], cwd.as_os_str().as_encoded_bytes());
        assert_eq!(buf[n - 1], 0);
    }

    #[test]
    fn readlink_proc_self_exe_matches_std() {
        let mut buf = [0u8; 4096];
        let n = unsafe { readlink(c"/proc/self/exe".as_ptr().cast(), &mut buf) }.expect("readlink");
        let exe = std::env::current_exe().unwrap();
        assert_eq!(&buf[..n], exe.as_os_str().as_encoded_bytes());
    }

    #[test]
    fn lseek_end_reports_the_file_size() {
        let path = format!("/tmp/__torajs_syscall_seek_{}\0", getpid());
        let p = path.as_ptr();
        let fd = unsafe { open_mode(p, O_RDWR | O_CREAT | O_TRUNC, 0o644) }.expect("create");
        unsafe { write(fd, b"twelve bytes") }.expect("write");
        let end = unsafe { syscall3(SYS_LSEEK, fd as i64, 0, SEEK_END as i64) };
        assert_eq!(end, 12);
        assert_eq!(
            unsafe { syscall3(SYS_LSEEK, fd as i64, 3, SEEK_SET as i64) },
            3
        );
        close(fd).expect("close");
        unsafe { unlink(p) }.expect("unlink");
    }

    /// `getdents64` records decode with the `DIRENT_*` offsets: the
    /// direct guard against a wrong `linux_dirent64` layout.
    #[test]
    fn getdents64_decodes_known_entries() {
        let dir = format!("/tmp/__torajs_syscall_ls_{}\0", getpid());
        let file = format!("/tmp/__torajs_syscall_ls_{}/marker.txt\0", getpid());
        let sub = format!("/tmp/__torajs_syscall_ls_{}/sub\0", getpid());
        unsafe {
            // a failed earlier run under a reused pid leaves these behind
            let _ = unlink(file.as_ptr());
            let _ = rmdir(sub.as_ptr());
            let _ = rmdir(dir.as_ptr());
            mkdir(dir.as_ptr(), MKDIR_DEFAULT_MODE).expect("mkdir");
            mkdir(sub.as_ptr(), MKDIR_DEFAULT_MODE).expect("mkdir sub");
            let fd = open_mode(file.as_ptr(), O_WRONLY | O_CREAT, 0o644).expect("marker");
            close(fd).expect("close marker");
        }
        let dfd = unsafe { open(dir.as_ptr(), O_RDONLY) }.expect("open dir");
        let mut buf = [0u8; 4096];
        let nbytes = unsafe { getdents64(dfd, &mut buf) }.expect("getdents64");
        assert_eq!(unsafe { getdents64(dfd, &mut buf[nbytes..]) }, Ok(0));
        close(dfd).expect("close dir");

        let (mut marker, mut subdir) = (false, false);
        let mut off = 0;
        while off < nbytes {
            let at = off + DIRENT_D_RECLEN_OFFSET;
            let reclen = u16::from_ne_bytes([buf[at], buf[at + 1]]) as usize;
            let name = &buf[off + DIRENT_D_NAME_OFFSET..off + reclen];
            let name = &name[..name.iter().position(|&b| b == 0).unwrap()];
            let is_dir = buf[off + DIRENT_D_TYPE_OFFSET] == DT_DIR;
            marker |= name == b"marker.txt" && !is_dir;
            subdir |= name == b"sub" && is_dir;
            off += reclen;
        }
        assert!(marker && subdir, "marker {marker} sub {subdir}");
        unsafe {
            unlink(file.as_ptr()).expect("unlink");
            rmdir(sub.as_ptr()).expect("rmdir sub");
            rmdir(dir.as_ptr()).expect("rmdir");
        }
    }

    const EXIT_PROBE: &str = "TORAJS_SYSCALL_EXIT_GROUP_PROBE";

    /// Run as a child by the test below, where `exit` from a test thread
    /// ends the whole harness process with the code; a no-op otherwise.
    #[test]
    fn exit_group_probe_child() {
        if std::env::var_os(EXIT_PROBE).is_some() {
            exit(42);
        }
    }

    #[test]
    fn exit_ends_the_whole_process() {
        let _children = crate::test_children::lock();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "safe::linux::tests::exit_group_probe_child"])
            .env(EXIT_PROBE, "1")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .expect("spawn");
        assert_eq!(status.code(), Some(42));
    }
}
