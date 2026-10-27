//! Safe-ish typed wrappers over the raw syscall trampoline.
//!
//! Each function decodes the negative-errno convention from the
//! raw trampoline into a `Result<T, Errno>`. They stay `unsafe`
//! where the underlying syscall demands valid pointers / mapped
//! memory (write/read/munmap), and safe where they don't (exit,
//! getpid).

use crate::sysno::*;

use crate::arch::{syscall0, syscall1, syscall3, syscall6};

#[cfg(target_os = "macos")]
mod darwin;
#[cfg(target_os = "macos")]
pub use darwin::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

/// Raw `errno` value (positive, matches `<sys/errno.h>`). Zero is
/// not a valid errno — wrappers that report success use `Ok(...)`
/// instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Errno(pub i32);

#[inline]
pub(crate) fn decode(raw: i64) -> Result<i64, Errno> {
    if raw < 0 {
        Err(Errno((-raw) as i32))
    } else {
        Ok(raw)
    }
}

/// `write(fd, buf) -> Ok(bytes_written) | Err(errno)`.
///
/// # Safety
///
/// `buf` must point to at least `buf.len()` valid bytes.
pub unsafe fn write(fd: i32, buf: &[u8]) -> Result<usize, Errno> {
    let n = unsafe { syscall3(SYS_WRITE, fd as i64, buf.as_ptr() as i64, buf.len() as i64) };
    decode(n).map(|x| x as usize)
}

/// `read(fd, buf) -> Ok(bytes_read) | Err(errno)`. Zero bytes
/// means EOF.
///
/// # Safety
///
/// `buf` must point to at least `buf.len()` writable bytes.
pub unsafe fn read(fd: i32, buf: &mut [u8]) -> Result<usize, Errno> {
    let n = unsafe {
        syscall3(
            SYS_READ,
            fd as i64,
            buf.as_mut_ptr() as i64,
            buf.len() as i64,
        )
    };
    decode(n).map(|x| x as usize)
}

/// `close(fd) -> Ok(()) | Err(errno)`.
pub fn close(fd: i32) -> Result<(), Errno> {
    let raw = unsafe { syscall1(SYS_CLOSE, fd as i64) };
    decode(raw).map(|_| ())
}

/// `getpid() -> pid` — current process id. Always succeeds with a
/// positive value.
pub fn getpid() -> i32 {
    let n = unsafe { syscall0(SYS_GETPID) };
    n as i32
}

/// `mmap` with the canonical "give me fresh zero-filled memory"
/// flags (`MAP_PRIVATE | MAP_ANON`, read+write, no backing file).
///
/// Returns a pointer to the start of the new region (kernel
/// zero-initialized) or `Err(errno)` on failure (the kernel
/// returns `MAP_FAILED` = -1 as a userspace sentinel, but at the
/// raw syscall level we see negative errno directly).
pub fn mmap_anon_rw(len: usize) -> Result<*mut u8, Errno> {
    let raw = unsafe {
        syscall6(
            SYS_MMAP,
            0, // addr — let kernel pick
            len as i64,
            (PROT_READ | PROT_WRITE) as i64,
            (MAP_PRIVATE | MAP_ANON) as i64,
            -1, // fd — required to be -1 for anon
            0,  // offset
        )
    };
    decode(raw).map(|p| p as *mut u8)
}

/// `munmap(addr, len)`. Caller MUST pass an `addr` that was
/// returned by a prior `mmap_anon_rw` (or other mmap variant)
/// and a matching `len`.
///
/// # Safety
///
/// Caller is responsible for the addr/len round-trip — passing
/// `(NULL, 0)` is harmless; passing arbitrary addresses is UB.
pub unsafe fn munmap(addr: *mut u8, len: usize) -> Result<(), Errno> {
    let raw = unsafe { syscall3(SYS_MUNMAP, addr as i64, len as i64, 0) };
    decode(raw).map(|_| ())
}

/// `madvise(addr, len, advice)` over a page-aligned range of a
/// mapping.
///
/// # Safety
///
/// `addr .. addr + len` lies inside a mapping this process owns; with
/// `MADV_FREE_REUSABLE` the bytes there may read back as zeros
/// afterwards, so nothing live may sit in the range.
pub unsafe fn madvise(addr: *mut u8, len: usize, advice: i32) -> Result<(), Errno> {
    let raw = unsafe { syscall3(SYS_MADVISE, addr as i64, len as i64, advice as i64) };
    decode(raw).map(|_| ())
}

/// `fstat(fd).st_size -> Ok(size_bytes) | Err(errno)` — size of an open
/// descriptor via `fstat64`. Reads only `st_size` out of the
/// 64-bit-inode `struct stat` (offset [`STAT_ST_SIZE_OFFSET`] in the
/// [`STAT_BUF_SIZE`]-byte buffer the kernel `copyout`s into).
pub fn fstat_size(fd: i32) -> Result<i64, Errno> {
    let mut buf = [0u8; STAT_BUF_SIZE];
    let raw = unsafe { syscall3(SYS_FSTAT, fd as i64, buf.as_mut_ptr() as i64, 0) };
    decode(raw)?;
    let off = STAT_ST_SIZE_OFFSET;
    Ok(i64::from_ne_bytes(buf[off..off + 8].try_into().unwrap()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_to_stdout() {
        let msg = b"v0.7-A1 step4 safe wrapper write\n";
        let n = unsafe { write(STDOUT_FD, msg) }.expect("write");
        assert_eq!(n, msg.len());
    }

    #[test]
    fn getpid_is_positive() {
        let pid = getpid();
        assert!(pid > 0);
    }

    #[test]
    fn mmap_roundtrip() {
        let len = 4096;
        let p = mmap_anon_rw(len).expect("mmap");
        // kernel zeroes anon memory; write + read sanity check
        unsafe {
            *p = 0xab;
            *p.add(4095) = 0xcd;
            assert_eq!(*p, 0xab);
            assert_eq!(*p.add(4095), 0xcd);
        }
        unsafe { munmap(p, len) }.expect("munmap");
    }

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
            assert!(madvise(p, len, MADV_FREE_REUSABLE).is_err());
        }
    }

    #[test]
    fn write_with_bad_fd_returns_errno() {
        let bad_fd = 99999;
        let err = unsafe { write(bad_fd, b"x") }.expect_err("expected EBADF");
        // EBADF on macOS = 9
        assert_eq!(err.0, 9, "got errno {}", err.0);
    }

    #[test]
    fn getentropy_fills_distinct_bytes() {
        let mut a = [0u8; 16];
        let mut b = [0u8; 16];
        unsafe { getentropy(&mut a) }.expect("getentropy a");
        unsafe { getentropy(&mut b) }.expect("getentropy b");
        // not all-zero (kernel filled it) and two draws differ
        // (collision over 128 bits is astronomically unlikely)
        assert_ne!(a, [0u8; 16], "buffer left all-zero");
        assert_ne!(a, b, "two entropy draws were identical");
    }

    #[test]
    fn open_read_close_localtime() {
        // /etc/localtime is a TZif symlink on every macOS install; this
        // exercises open + read + close end-to-end against a real file.
        let path = b"/etc/localtime\0";
        let fd = unsafe { open(path.as_ptr(), O_RDONLY) }.expect("open /etc/localtime");
        assert!(fd >= 0, "fd = {fd}");
        let mut magic = [0u8; 5];
        let n = unsafe { read(fd, &mut magic) }.expect("read magic");
        assert_eq!(n, 5, "short read");
        // version byte (magic[4]) varies by tzdata vintage (2 / 3); the
        // 4-byte "TZif" identifier is the stable invariant.
        assert_eq!(&magic[..4], b"TZif", "not a TZif file: {magic:?}");
        close(fd).expect("close");
    }

    #[test]
    fn open_nonexistent_returns_errno() {
        let path = b"/nonexistent/torajs/tz/file\0";
        let err = unsafe { open(path.as_ptr(), O_RDONLY) }.expect_err("expected ENOENT");
        // ENOENT on macOS = 2
        assert_eq!(err.0, 2, "got errno {}", err.0);
    }

    #[test]
    fn gettimeofday_returns_plausible_epoch() {
        let (sec, usec) = gettimeofday().expect("gettimeofday");
        // any real wall clock is well past 2023-11-14 (1_700_000_000);
        // a zero/garbage result would mean the kernel copyout layout is
        // wrong and the struct never got filled.
        assert!(sec > 1_700_000_000, "tv_sec = {sec} not a plausible epoch");
        assert!(
            (0..1_000_000).contains(&usec),
            "tv_usec = {usec} out of [0, 1_000_000) range"
        );
    }

    #[test]
    fn gettimeofday_monotone_nondecreasing() {
        let (s1, u1) = gettimeofday().expect("first");
        let (s2, u2) = gettimeofday().expect("second");
        // wall clock must not run backwards across two back-to-back reads
        let t1 = s1 as i128 * 1_000_000 + u1 as i128;
        let t2 = s2 as i128 * 1_000_000 + u2 as i128;
        assert!(t2 >= t1, "clock went backwards: {t1} -> {t2}");
    }

    #[test]
    fn getentropy_over_256_fails() {
        // kernel caps a single request at 256 bytes; a 257-byte ask
        // returns an error. The exact errno is kernel-specific (macOS
        // returns EINVAL=22, the man page documents EIO) so we only
        // assert it failed with a real (non-zero) errno, not the value.
        let mut too_big = [0u8; 257];
        let err = unsafe { getentropy(&mut too_big) }.expect_err("expected error for >256");
        assert_ne!(err.0, 0, "errno should be non-zero on failure");
    }

    #[test]
    fn fs_file_create_write_stat_unlink() {
        // open(O_CREAT) -> write -> close -> stat_size (path) ==
        // fstat_size (fd) == bytes written -> unlink -> stat ENOENT.
        let path = format!("/tmp/__torajs_syscall_fs_{}.tmp\0", getpid());
        let p = path.as_bytes().as_ptr();
        let fd = unsafe { open_mode(p, O_WRONLY | O_CREAT | O_TRUNC, 0o644) }.expect("create");
        let data = b"hello fs";
        let n = unsafe { write(fd, data) }.expect("write");
        assert_eq!(n, data.len());
        close(fd).expect("close");

        let sz = unsafe { stat_size(p) }.expect("stat_size");
        assert_eq!(sz, data.len() as i64, "stat_size mismatch");

        let rfd = unsafe { open(p, O_RDONLY) }.expect("reopen");
        let fsz = fstat_size(rfd).expect("fstat_size");
        assert_eq!(fsz, data.len() as i64, "fstat_size mismatch");
        close(rfd).expect("close rfd");

        unsafe { unlink(p) }.expect("unlink");
        let err = unsafe { stat_size(p) }.expect_err("expected ENOENT after unlink");
        assert_eq!(err.0, 2, "got errno {}", err.0);
    }

    #[test]
    fn fs_mkdir_rmdir_roundtrip() {
        let path = format!("/tmp/__torajs_syscall_dir_{}\0", getpid());
        let p = path.as_bytes().as_ptr();
        let _ = unsafe { rmdir(p) }; // best-effort cleanup from a crashed run
        unsafe { mkdir(p, MKDIR_DEFAULT_MODE) }.expect("mkdir");
        let sz = unsafe { stat_size(p) }.expect("stat_size dir");
        assert!(sz >= 0, "dir st_size {sz}");
        unsafe { rmdir(p) }.expect("rmdir");
        let err = unsafe { stat_size(p) }.expect_err("expected ENOENT after rmdir");
        assert_eq!(err.0, 2, "got errno {}", err.0);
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
