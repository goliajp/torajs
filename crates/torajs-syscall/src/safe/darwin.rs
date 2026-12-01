//! The wrappers whose Darwin form has no shared counterpart: XNU keeps
//! the plain path calls (`open`, `unlink`, `mkdir`, `stat64`), `exit`
//! ends the whole process, `getentropy` and `gettimeofday` are real
//! syscalls, and `fcntl(F_GETPATH)` / `getdirentries64` stand in for
//! the Linux `getcwd` / `getdents64`.

use super::{Errno, decode};
use crate::arch::{syscall1, syscall3, syscall6};
use crate::sysno::*;

/// `open(path, flags) -> Ok(fd) | Err(errno)`. The third `mode`
/// syscall arg is passed 0 — only meaningful with `O_CREAT`, which the
/// read-only metal-time-zone use never sets.
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string.
pub unsafe fn open(path: *const u8, flags: i32) -> Result<i32, Errno> {
    let raw = unsafe { syscall3(SYS_OPEN, path as i64, flags as i64, 0) };
    decode(raw).map(|fd| fd as i32)
}

/// `readlink(path, buf) -> Ok(len) | Err(errno)` — read a symlink's
/// target into `buf` (the kernel does NOT NUL-terminate; the returned
/// length is authoritative, and a full buffer means truncation).
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string; `buf` must point to
/// at least `buf.len()` writable bytes.
pub unsafe fn readlink(path: *const u8, buf: &mut [u8]) -> Result<usize, Errno> {
    let n = unsafe {
        syscall3(
            SYS_READLINK,
            path as i64,
            buf.as_mut_ptr() as i64,
            buf.len() as i64,
        )
    };
    decode(n).map(|x| x as usize)
}

/// `exit(code) -> !`. Process terminates; never returns. On Darwin
/// `SYS_EXIT` ends the whole process; a Linux port needs `exit_group`
/// (`exit` there ends only the calling thread).
pub fn exit(code: i32) -> ! {
    unsafe { syscall1(SYS_EXIT, code as i64) };
    // Unreachable — kernel won't return from SYS_EXIT. The loop
    // satisfies the `!` return type if the syscall ever did.
    loop {
        core::hint::spin_loop();
    }
}

/// `getentropy(buf) -> Ok(()) | Err(errno)` — fill `buf` with
/// `buf.len()` cryptographically-secure random bytes from the kernel
/// CSPRNG. The kernel caps a single request at 256 bytes; larger
/// requests fail with `EIO`.
///
/// This is the metal-level seed source for `Math.random` — it
/// replaces `SystemTime::now()` (which drags libc `clock_gettime` /
/// `__error` / `strerror_r` / `memset` into the user binary) with a
/// single `svc` and gives crypto-quality entropy (the seed quality
/// V8 / SpiderMonkey use), not wall-clock time.
///
/// # Safety
///
/// `buf` must point to at least `buf.len()` writable bytes.
pub unsafe fn getentropy(buf: &mut [u8]) -> Result<(), Errno> {
    let raw = unsafe { syscall3(SYS_GETENTROPY, buf.as_mut_ptr() as i64, buf.len() as i64, 0) };
    decode(raw).map(|_| ())
}

/// macOS 64-bit userland `struct timeval`. `tv_sec` is
/// `__darwin_time_t` (`long`, 64-bit); `tv_usec` is
/// `__darwin_suseconds_t` (`__int32_t`, 32-bit) — verified against the
/// SDK `<sys/_types/_timeval.h>`. Under `#[repr(C)]` this lays out as
/// 8 bytes `tv_sec` + 4 bytes `tv_usec` + 4 bytes tail padding = 16
/// bytes, matching XNU's `user64_timeval` `copyout` layout exactly.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct Timeval {
    tv_sec: i64,
    tv_usec: i32,
}

/// `gettimeofday() -> Ok((tv_sec, tv_usec)) | Err(errno)` — wall-clock
/// time since the UNIX epoch (`tv_sec` seconds, `tv_usec` the
/// sub-second microseconds remainder).
///
/// This is the metal-level time source for `Date.now()` / `new Date()`.
/// It replaces `std::time::SystemTime::now()`, which drags libc
/// `clock_gettime` / `__error` / `strerror_r` into the user binary:
/// macOS has no `clock_gettime` syscall, so std routes it through the
/// libc commpage wrapper. A single `svc` to `SYS_gettimeofday` has the
/// kernel `copyout` the result into our `timeval`, and `decode` never
/// touches libc `errno` — which is exactly why the syscall path stays
/// free of `__error` / `strerror_r`.
///
/// Safe (no caller-supplied pointers): the `timeval` is stack-local and
/// the `tzp` / `mach_absolute_time` out-pointers are passed NULL.
pub fn gettimeofday() -> Result<(i64, i32), Errno> {
    let mut tv = Timeval {
        tv_sec: 0,
        tv_usec: 0,
    };
    let raw = unsafe { syscall3(SYS_GETTIMEOFDAY, &mut tv as *mut Timeval as i64, 0, 0) };
    // On success XNU returns 0 (or echoes tv_sec via x0 on some
    // kernels) — both non-negative, so `decode` yields `Ok` and we read
    // the authoritative value from the `copyout`'d struct. On failure
    // x0 carries a negative errno, which `decode` surfaces as `Err`.
    decode(raw).map(|_| (tv.tv_sec, tv.tv_usec))
}

/// `open(path, flags, mode) -> Ok(fd) | Err(errno)`. Unlike [`open`],
/// this passes the third `mode` syscall arg — required when `flags`
/// includes `O_CREAT` (e.g. `writeFileSync` creating a new file).
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string.
pub unsafe fn open_mode(path: *const u8, flags: i32, mode: i32) -> Result<i32, Errno> {
    let raw = unsafe { syscall3(SYS_OPEN, path as i64, flags as i64, mode as i64) };
    decode(raw).map(|fd| fd as i32)
}

/// `unlink(path) -> Ok(()) | Err(errno)` — remove a file.
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string.
pub unsafe fn unlink(path: *const u8) -> Result<(), Errno> {
    let raw = unsafe { syscall1(SYS_UNLINK, path as i64) };
    decode(raw).map(|_| ())
}

/// `access(path, mode) -> Ok(()) | Err(errno)` — whether the caller
/// may reach `path` in `mode` (`F_OK` 0, or any of `R_OK` 4 / `W_OK` 2
/// / `X_OK` 1).
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string.
pub unsafe fn access(path: *const u8, mode: i32) -> Result<(), Errno> {
    let raw = unsafe { syscall3(SYS_ACCESS, path as i64, mode as i64, 0) };
    decode(raw).map(|_| ())
}

/// `mkdir(path, mode) -> Ok(()) | Err(errno)` — create a directory.
/// Pass [`MKDIR_DEFAULT_MODE`] for `std::fs::create_dir` parity.
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string.
pub unsafe fn mkdir(path: *const u8, mode: i32) -> Result<(), Errno> {
    // mkdir takes 2 args; the trampoline's third slot is passed 0.
    let raw = unsafe { syscall3(SYS_MKDIR, path as i64, mode as i64, 0) };
    decode(raw).map(|_| ())
}

/// `rmdir(path) -> Ok(()) | Err(errno)` — remove an empty directory.
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string.
pub unsafe fn rmdir(path: *const u8) -> Result<(), Errno> {
    let raw = unsafe { syscall1(SYS_RMDIR, path as i64) };
    decode(raw).map(|_| ())
}

/// `stat(path).st_size -> Ok(size_bytes) | Err(errno)` — size by path
/// via `stat64`. Same `st_size` extraction as [`super::fstat_size`]. Backs
/// `statSync(path).size`, and via the `Err` arm `existsSync`.
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string.
pub unsafe fn stat_size(path: *const u8) -> Result<i64, Errno> {
    let mut buf = [0u8; STAT_BUF_SIZE];
    let raw = unsafe { syscall3(SYS_STAT64, path as i64, buf.as_mut_ptr() as i64, 0) };
    decode(raw)?;
    let off = STAT_ST_SIZE_OFFSET;
    Ok(i64::from_ne_bytes(buf[off..off + 8].try_into().unwrap()))
}

/// `fcntl(fd, F_GETPATH, buf) -> Ok(()) | Err(errno)` — fill `buf`
/// with the NUL-terminated absolute path of an open fd's underlying
/// vnode. macOS has no dedicated `getcwd(2)` syscall; the libc
/// `getcwd(3)` impl is `open(".") + fcntl(F_GETPATH) + close`,
/// which is exactly what `process.cwd()` walks via this wrapper.
///
/// # Safety
///
/// `fd` must be an open file descriptor; `buf` must be at least
/// `PATH_MAX` (1024) bytes — pass `[0u8; 4096]` to match the
/// runtime path-buffer convention.
pub unsafe fn fcntl_getpath(fd: i32, buf: &mut [u8]) -> Result<(), Errno> {
    let raw = unsafe {
        syscall3(
            SYS_FCNTL,
            fd as i64,
            F_GETPATH as i64,
            buf.as_mut_ptr() as i64,
        )
    };
    decode(raw).map(|_| ())
}

/// `getdirentries64(fd, buf, &mut basep) -> Ok(bytes_written) | Err`.
/// Fills `buf` with packed variable-length `struct dirent` records;
/// returns 0 at end of directory. `basep` carries the opaque directory
/// seek position — pass the same `i64` back across calls to page
/// through a large directory. Caller decodes records using the
/// `DIRENT_*` offset constants. Backs `readdirSync`.
///
/// # Safety
///
/// `fd` must be an open directory descriptor; `buf` must be writable
/// for `buf.len()` bytes.
pub unsafe fn getdirentries64(fd: i32, buf: &mut [u8], basep: &mut i64) -> Result<usize, Errno> {
    let n = unsafe {
        syscall6(
            SYS_GETDIRENTRIES64,
            fd as i64,
            buf.as_mut_ptr() as i64,
            buf.len() as i64,
            basep as *mut i64 as i64,
            0,
            0,
        )
    };
    decode(n).map(|x| x as usize)
}

#[cfg(test)]
mod tests {
    use crate::safe::*;

    /// A touched page given back with `MADV_FREE_REUSABLE` is still
    /// mapped and writable after `MADV_FREE_REUSE`; an unmapped range
    /// is refused.
    #[test]
    fn madvise_reusable_then_reuse_keeps_the_mapping_writable() {
        let len = 16384;
        let p = mmap_anon_rw(len).expect("mmap");
        unsafe {
            *p = 0x11;
            madvise(p, len, MADV_FREE_REUSABLE).expect("madvise reusable");
            madvise(p, len, MADV_FREE_REUSE).expect("madvise reuse");
            *p.add(len - 1) = 0x22;
            assert_eq!(*p.add(len - 1), 0x22);
            munmap(p, len).expect("munmap");
            // not `p` again: once unmapped, another test thread's mmap may
            // take that range before the call. the second-highest 16 KiB
            // range sits above the user address space, so no thread can
            // ever map it, and its end does not wrap (the top one fails
            // with EINVAL on the range check instead of ENOMEM)
            let unmapped = ((usize::MAX & !(len - 1)) - len) as *mut u8;
            if !translated() {
                assert_eq!(madvise(unmapped, len, MADV_FREE_REUSABLE), Err(Errno(12)));
            }
        }
    }

    /// Whether this x86_64 process runs translated on arm64. Rosetta
    /// shows it 4 KiB pages over the host's 16 KiB ones and accepts
    /// advice on a range just unmapped, through libc as through the
    /// trap.
    fn translated() -> bool {
        unsafe extern "C" {
            fn sysctlbyname(
                name: *const u8,
                old: *mut i32,
                oldlen: *mut usize,
                new: *const u8,
                newlen: usize,
            ) -> i32;
        }
        let (mut v, mut n) = (0i32, 4usize);
        let rc = unsafe {
            sysctlbyname(
                c"sysctl.proc_translated".as_ptr().cast(),
                &mut v,
                &mut n,
                core::ptr::null(),
                0,
            )
        };
        rc == 0 && v == 1
    }

    #[test]
    fn fs_getdirentries_decodes_known_entry() {
        // mkdir + create one marker file, then list via getdirentries64
        // and decode records using the DIRENT_* offsets — this is the
        // direct guard against a wrong struct-dirent layout.
        let dir = format!("/tmp/__torajs_syscall_ls_{}\0", getpid());
        let db = dir.as_bytes().as_ptr();
        let _ = unsafe { rmdir(db) };
        unsafe { mkdir(db, MKDIR_DEFAULT_MODE) }.expect("mkdir ls");
        let file = format!("/tmp/__torajs_syscall_ls_{}/marker.txt\0", getpid());
        let fb = file.as_bytes().as_ptr();
        let fd = unsafe { open_mode(fb, O_WRONLY | O_CREAT | O_TRUNC, 0o644) }.expect("marker");
        close(fd).expect("close marker");

        let dfd = unsafe { open(db, O_RDONLY) }.expect("open dir");
        let mut buf = [0u8; 4096];
        let mut basep: i64 = 0;
        let nbytes =
            unsafe { getdirentries64(dfd, &mut buf, &mut basep) }.expect("getdirentries64");
        assert!(nbytes > 0, "empty directory read");
        close(dfd).expect("close dir");

        let mut found = false;
        let mut off = 0usize;
        while off < nbytes {
            let reclen = u16::from_ne_bytes(
                buf[off + DIRENT_D_RECLEN_OFFSET..off + DIRENT_D_RECLEN_OFFSET + 2]
                    .try_into()
                    .unwrap(),
            ) as usize;
            let namlen = u16::from_ne_bytes(
                buf[off + DIRENT_D_NAMLEN_OFFSET..off + DIRENT_D_NAMLEN_OFFSET + 2]
                    .try_into()
                    .unwrap(),
            ) as usize;
            let name = &buf[off + DIRENT_D_NAME_OFFSET..off + DIRENT_D_NAME_OFFSET + namlen];
            if name == b"marker.txt" {
                found = true;
            }
            if reclen == 0 {
                break;
            }
            off += reclen;
        }
        assert!(found, "marker.txt not decoded from directory listing");

        unsafe { unlink(fb) }.expect("unlink marker");
        unsafe { rmdir(db) }.expect("rmdir ls");
    }
}
