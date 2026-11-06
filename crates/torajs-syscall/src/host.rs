//! Host facilities whose form differs per OS, behind one shape: the
//! runtime crates above this one call these and name no OS themselves.
//!
//! Listing a directory, the working directory, giving pages back to the
//! kernel, the running executable's path, the process's start time,
//! parking a thread on a word, reading the frame chain, and sending an
//! HTTP request. The per-OS halves sit in `host/darwin.rs` and
//! `host/linux.rs`; what depends only on the instruction set sits here.
//!
//! Every runtime archive carries this crate's object, so a facility
//! only some of them use is `#[inline]` all the way down: it is compiled
//! into the crate that calls it and not into each archive.

use core::ffi::{CStr, c_void};
use core::sync::atomic::AtomicU32;

use crate::safe::Errno;

#[cfg(target_os = "macos")]
mod darwin;
#[cfg(target_os = "macos")]
use darwin as os;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as os;

pub use os::{DirNames, PLATFORM, ReadDir};

/// Open the directory at `path` for listing.
///
/// # Safety
///
/// `path` must point to a NUL-terminated C string.
#[inline]
pub unsafe fn readdir(path: *const u8) -> Result<ReadDir, Errno> {
    unsafe { os::readdir(path) }
}

/// Write the working directory's absolute path into `buf` and return
/// its length, NUL not counted.
#[inline]
pub fn cwd(buf: &mut [u8; 4096]) -> Result<usize, Errno> {
    os::cwd(buf)
}

/// The `madvise` advice that takes pages out of the resident set and
/// leaves them mapped; they read back as their old bytes or as zeros.
pub const fn release_pages_advice() -> i32 {
    os::RELEASE_PAGES_ADVICE
}

/// The `madvise` advice due on released pages before they are written
/// again, where the host asks for one.
pub const fn reuse_pages_advice() -> Option<i32> {
    os::REUSE_PAGES_ADVICE
}

/// The running executable's path, written NUL-terminated into `buf`,
/// and its length; `None` when the host does not answer. A path longer
/// than `buf` holds is refused on Darwin and cut short on Linux.
#[inline]
pub fn self_exe_path(buf: &mut [u8]) -> Option<usize> {
    os::self_exe_path(buf)
}

/// The running executable's canonical absolute path (no `.`, `..` or
/// symlink in it), written NUL-terminated into `buf`, and its length;
/// `None` when the host does not answer.
#[inline]
pub fn self_exe_realpath(buf: &mut [u8; 4096]) -> Option<usize> {
    os::self_exe_realpath(buf)
}

/// The process's start as wall-clock milliseconds since the epoch,
/// `None` when the kernel does not answer.
#[inline]
pub fn process_start_ms() -> Option<f64> {
    os::process_start_ms()
}

/// Park until `*word != value` or a wake arrives; returns at once when
/// the word already differs. Spurious returns happen, so the caller
/// re-checks the word.
#[inline]
pub fn atomic_wait(word: &AtomicU32, value: u32) {
    os::atomic_wait(word, value)
}

/// Wake one thread parked on `word`.
#[inline]
pub fn atomic_wake_one(word: &AtomicU32) {
    os::atomic_wake_one(word)
}

/// Why a request got no HTTP response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpError {
    /// The host has no HTTP client to hand a request to.
    NoClient,
    /// No connection to the server could be made.
    ConnectFailed,
    /// The host name did not resolve.
    HostNotFound,
    /// The exchange failed some other way: TLS, a reset, a timeout, a
    /// malformed answer.
    Transport,
}

/// GET `url` through the host's HTTP client, following redirects, and
/// append the response body to `body`. `Ok(status)` is the HTTP status
/// of the response that came back.
#[inline]
pub fn http_get(url: &CStr, body: &mut Vec<u8>) -> Result<i64, HttpError> {
    os::http_get(url, body)
}

/// Write a report of `frames`, as [`capture_backtrace`] filled them, to
/// stderr, naming `self_path` as the executable. `frames[0]` is the
/// reporting function's own and is left out.
///
/// # Safety
///
/// Every frame is a return address in this process.
#[inline]
pub unsafe fn write_backtrace(self_path: &[u8], frames: &[*mut c_void]) {
    unsafe { os::write_backtrace(self_path, frames) }
}

/// Counter ticks of a monotonic clock that is never set back with the
/// wall clock; [`monotonic_hz`] of them make a second.
///
/// On arm64 the generic timer's virtual count (`CNTVCT_EL0`).
#[cfg(target_arch = "aarch64")]
#[inline]
pub fn monotonic_ticks() -> u64 {
    let t: u64;
    unsafe { core::arch::asm!("mrs {}, cntvct_el0", out(reg) t, options(nomem, nostack)) };
    t
}

/// Ticks per second of [`monotonic_ticks`].
#[cfg(target_arch = "aarch64")]
#[inline]
pub fn monotonic_hz() -> u64 {
    let f: u64;
    unsafe { core::arch::asm!("mrs {}, cntfrq_el0", out(reg) f, options(nomem, nostack)) };
    f
}

/// Counter ticks of a monotonic clock that is never set back with the
/// wall clock; [`monotonic_hz`] of them make a second.
///
/// Nanoseconds on `CLOCK_MONOTONIC`. The TSC's rate is not exposed to
/// user space and need not be constant, and the runtime does not look
/// up vDSO symbols, so the clock is read through the syscall.
#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
#[inline]
pub fn monotonic_ticks() -> u64 {
    let mut ts = [0i64; 2];
    unsafe {
        crate::arch::syscall3(
            crate::sysno::SYS_CLOCK_GETTIME,
            crate::sysno::CLOCK_MONOTONIC as i64,
            ts.as_mut_ptr() as i64,
            0,
        )
    };
    ts[0] as u64 * 1_000_000_000 + ts[1] as u64
}

/// Ticks per second of [`monotonic_ticks`].
#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
#[inline]
pub fn monotonic_hz() -> u64 {
    1_000_000_000
}

/// Fill `frames` with the return addresses of the calling chain, the
/// caller's own first, and return how many were filled.
///
/// Through libc `backtrace(3)` wherever a libc is linked. Inlined so
/// the frame `backtrace` starts from is the caller's, and so the libc
/// name stays in the caller's object rather than in every archive
/// that carries this crate.
#[cfg(not(all(target_os = "linux", target_env = "musl", torajs_panic_runtime_active)))]
#[inline(always)]
pub fn capture_backtrace(frames: &mut [*mut c_void]) -> usize {
    unsafe extern "C" {
        fn backtrace(frames: *mut *mut c_void, size: core::ffi::c_int) -> core::ffi::c_int;
    }
    let n = unsafe { backtrace(frames.as_mut_ptr(), frames.len() as core::ffi::c_int) };
    n as usize
}

/// Fill `frames` with the return addresses of the calling chain, the
/// caller's own first, and return how many were filled.
///
/// The static Linux target links no libc to provide `backtrace(3)`:
/// this walks the frame records chained from the frame pointer, its
/// own first. An AAPCS64 record (`x29`) and a SysV x86-64 one (`rbp`,
/// as `push rbp; mov rbp, rsp` leaves it) have the same shape: the
/// caller's record, then the return address. The target keeps a frame
/// record in every non-leaf function and `_start` is entered with the
/// frame pointer zero, which ends the chain; a record outside the main
/// thread's stack, or one not above the last, ends it too.
#[cfg(all(target_os = "linux", target_env = "musl", torajs_panic_runtime_active))]
#[inline(never)]
pub fn capture_backtrace(frames: &mut [*mut c_void]) -> usize {
    unsafe extern "C" {
        /// The address of the auxiliary vector, which the link's
        /// `_start` stores before anything runs. It sits on the initial
        /// stack, above every frame of the main thread.
        static __torajs_auxv: *const u64;
    }
    let top = unsafe { __torajs_auxv } as usize;
    let mut fp: usize;
    #[cfg(target_arch = "aarch64")]
    unsafe {
        core::arch::asm!("mov {}, x29", out(reg) fp, options(nomem, nostack))
    };
    #[cfg(target_arch = "x86_64")]
    unsafe {
        core::arch::asm!("mov {}, rbp", out(reg) fp, options(nomem, nostack))
    };
    let mut n = 0;
    while n < frames.len() && fp != 0 && fp.is_multiple_of(16) && fp + 16 <= top {
        let (next, lr) = unsafe { (*(fp as *const usize), *((fp + 8) as *const usize)) };
        frames[n] = lr as *mut c_void;
        n += 1;
        if next <= fp {
            break;
        }
        fp = next;
    }
    n
}

/// The outermost record on the calling thread's frame chain, a few
/// hundred bytes below the top of its stack; `None` where the chain
/// cannot be walked. Each record's first word is its caller's record,
/// which lies above it; the chain ends at zero. The record pointer is
/// `x29` on arm64 and `rbp` on x86-64.
///
/// Artifacts are linked for arm64 Mach-O and for static Linux ELF on
/// arm64 and x86-64 (musl), whose `_start` is entered with a zero frame
/// pointer that ends the chain the same way. An x86-64 glibc host keeps
/// no frame record in its prebuilt std or libc, so the chain cannot be
/// walked there.
#[cfg(any(
    all(
        target_arch = "aarch64",
        any(target_vendor = "apple", target_os = "linux")
    ),
    all(target_arch = "x86_64", target_os = "linux", target_env = "musl")
))]
#[inline]
pub fn outermost_frame() -> Option<usize> {
    let mut fp: usize;
    #[cfg(target_arch = "aarch64")]
    unsafe {
        core::arch::asm!("mov {}, x29", out(reg) fp, options(nomem, nostack, preserves_flags));
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        core::arch::asm!("mov {}, rbp", out(reg) fp, options(nomem, nostack, preserves_flags));
    }
    loop {
        let next = unsafe { (fp as *const usize).read() };
        if next <= fp {
            return Some(fp);
        }
        fp = next;
    }
}

/// The outermost record on the calling thread's frame chain; `None`
/// where the chain cannot be walked, as here.
#[cfg(not(any(
    all(
        target_arch = "aarch64",
        any(target_vendor = "apple", target_os = "linux")
    ),
    all(target_arch = "x86_64", target_os = "linux", target_env = "musl")
)))]
#[inline]
pub fn outermost_frame() -> Option<usize> {
    None
}

/// The size in bytes the kernel gives the main thread's stack at exec:
/// the soft stack limit, with an unlimited one read as the size the
/// host then actually leaves.
#[inline]
pub fn main_stack_size() -> Result<u64, Errno> {
    crate::stack_limit().map(os::main_stack_size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cwd_matches_std() {
        let mut buf = [0u8; 4096];
        let n = cwd(&mut buf).expect("cwd");
        let want = std::env::current_dir().expect("current_dir");
        assert_eq!(&buf[..n], want.as_os_str().as_encoded_bytes());
    }

    #[test]
    fn self_exe_path_matches_std() {
        let mut buf = [0u8; 4096];
        let n = self_exe_path(&mut buf).expect("self_exe_path");
        assert_eq!(buf[n], 0);
        let want = std::env::current_exe().expect("current_exe");
        let got = std::fs::canonicalize(std::str::from_utf8(&buf[..n]).unwrap()).unwrap();
        assert_eq!(got, std::fs::canonicalize(want).unwrap());
    }

    #[test]
    fn self_exe_realpath_is_canonical() {
        let mut buf = [0u8; 4096];
        let n = self_exe_realpath(&mut buf).expect("self_exe_realpath");
        assert_eq!(buf[n], 0);
        let got = std::str::from_utf8(&buf[..n]).unwrap();
        let want = std::fs::canonicalize(std::env::current_exe().unwrap()).unwrap();
        assert_eq!(std::path::Path::new(got), want);
    }

    #[test]
    fn readdir_lists_a_created_entry() {
        let dir = format!("/tmp/__torajs_syscall_host_ls_{}\0", crate::getpid());
        let file = format!(
            "/tmp/__torajs_syscall_host_ls_{}/marker.txt\0",
            crate::getpid()
        );
        let (db, fb) = (dir.as_ptr(), file.as_ptr());
        let _ = unsafe { crate::rmdir(db) };
        unsafe { crate::mkdir(db, crate::sysno::MKDIR_DEFAULT_MODE) }.expect("mkdir");
        let flags = crate::sysno::O_WRONLY | crate::sysno::O_CREAT | crate::sysno::O_TRUNC;
        let fd = unsafe { crate::open_mode(fb, flags, 0o644) }.expect("create marker");
        crate::close(fd).expect("close marker");

        let mut d = unsafe { readdir(db) }.expect("readdir");
        let mut buf = [0u8; 8192];
        let mut names = Vec::new();
        while let Some(batch) = d.next_batch(&mut buf).expect("next_batch") {
            names.extend(batch.map(<[u8]>::to_vec));
        }
        d.close().expect("close dir");
        names.sort();
        assert_eq!(
            names,
            [b".".to_vec(), b"..".to_vec(), b"marker.txt".to_vec()]
        );

        unsafe { crate::unlink(fb) }.expect("unlink");
        unsafe { crate::rmdir(db) }.expect("rmdir");
    }

    #[test]
    fn readdir_missing_is_an_error() {
        assert!(unsafe { readdir(c"/nonexistent/torajs/dir".as_ptr().cast()) }.is_err());
    }

    #[test]
    fn release_then_reuse_keeps_the_mapping_writable() {
        let len = 16384;
        let p = crate::mmap_anon_rw(len).expect("mmap");
        unsafe {
            *p = 0x11;
            crate::madvise(p, len, release_pages_advice()).expect("release");
            if let Some(advice) = reuse_pages_advice() {
                crate::madvise(p, len, advice).expect("reuse");
            }
            *p.add(len - 1) = 0x22;
            assert_eq!(*p.add(len - 1), 0x22);
            crate::munmap(p, len).expect("munmap");
        }
    }

    #[test]
    fn process_start_precedes_now() {
        let start = process_start_ms().expect("process_start_ms");
        let (sec, usec) = crate::gettimeofday().expect("gettimeofday");
        let now = sec as f64 * 1000.0 + usec as f64 / 1000.0;
        assert!(start <= now && now - start < 3_600_000.0, "{start} {now}");
    }

    #[test]
    fn monotonic_ticks_do_not_go_back() {
        let a = monotonic_ticks();
        let b = monotonic_ticks();
        assert!(b >= a);
        assert!(monotonic_hz() > 0);
    }

    #[test]
    fn atomic_wait_returns_when_the_word_differs() {
        let w = AtomicU32::new(1);
        atomic_wait(&w, 0);
        atomic_wake_one(&w);
    }

    #[test]
    fn capture_backtrace_fills_frames() {
        let mut frames = [core::ptr::null_mut(); 32];
        let n = capture_backtrace(&mut frames);
        assert!(n > 1 && n <= 32, "{n}");
        assert!(frames[..n].iter().all(|f| !f.is_null()));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn frame_chain_ends_at_the_top_of_the_stack() {
        unsafe extern "C" {
            fn pthread_self() -> *mut c_void;
            fn pthread_get_stackaddr_np(t: *mut c_void) -> *mut c_void;
        }
        let top = unsafe { pthread_get_stackaddr_np(pthread_self()) } as usize;
        let last = outermost_frame().expect("walkable chain");
        let here = &top as *const usize as usize;
        assert!(
            here < last && last < top,
            "{last:#x} outside the stack below {top:#x}"
        );
        assert!(
            top - last < 64 << 10,
            "{last:#x} far below the top {top:#x}"
        );
    }

    #[test]
    fn main_stack_size_is_positive() {
        assert!(main_stack_size().expect("main_stack_size") > 0);
    }
}
