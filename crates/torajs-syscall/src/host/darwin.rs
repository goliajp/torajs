//! The Darwin half of the host facilities. XNU has no `getcwd`
//! syscall, lists directories through `getdirentries64`, pairs a
//! reusable / reuse advice for released pages, parks threads with
//! `__ulock_wait` / `__ulock_wake`, and keeps a process's start time
//! in its `kinfo_proc`. The executable's path and backtrace
//! symbolication go through libSystem and `atos`, HTTP through
//! libcurl.

use core::ffi::{CStr, c_char, c_void};
use core::sync::atomic::AtomicU32;

use crate::arch::{syscall0, syscall3, syscall6};
use crate::safe::{Errno, close, fcntl_getpath, getdirentries64, open};
use crate::sysno::*;

mod http;
pub(super) use http::http_send;

/// `process.platform`.
pub const PLATFORM: &str = "darwin";

/// Darwin marks released pages reusable, and they are marked reused
/// before they are written again.
pub(super) const RELEASE_PAGES_ADVICE: i32 = MADV_FREE_REUSABLE;
pub(super) const REUSE_PAGES_ADVICE: Option<i32> = Some(MADV_FREE_REUSE);

/// A directory open for listing; the listing position travels in
/// `basep` from one `getdirentries64` to the next.
pub struct ReadDir {
    fd: i32,
    basep: i64,
}

#[inline]
pub(super) unsafe fn readdir(path: *const u8) -> Result<ReadDir, Errno> {
    let fd = unsafe { open(path, O_RDONLY) }?;
    Ok(ReadDir { fd, basep: 0 })
}

impl ReadDir {
    /// Read the next batch of entries into `buf`, `None` once the
    /// listing is done. `.` and `..` are listed like any entry.
    #[inline]
    pub fn next_batch<'b>(&mut self, buf: &'b mut [u8]) -> Result<Option<DirNames<'b>>, Errno> {
        let end = unsafe { getdirentries64(self.fd, buf, &mut self.basep) }?;
        Ok((end != 0).then_some(DirNames { buf, end, pos: 0 }))
    }

    /// Close the directory.
    #[inline]
    pub fn close(self) -> Result<(), Errno> {
        close(self.fd)
    }
}

/// The names in one batch of `struct dirent` records: `d_reclen` steps
/// from one record to the next and `d_namlen` bytes from `d_name` are
/// the name, its NUL left out.
pub struct DirNames<'b> {
    buf: &'b [u8],
    end: usize,
    pos: usize,
}

impl<'b> Iterator for DirNames<'b> {
    type Item = &'b [u8];

    #[inline]
    fn next(&mut self) -> Option<&'b [u8]> {
        let (buf, pos) = (self.buf, self.pos);
        if pos >= self.end {
            return None;
        }
        let field = |off: usize| u16::from_ne_bytes([buf[pos + off], buf[pos + off + 1]]) as usize;
        let reclen = field(DIRENT_D_RECLEN_OFFSET);
        let namlen = field(DIRENT_D_NAMLEN_OFFSET);
        let start = pos + DIRENT_D_NAME_OFFSET;
        // the kernel never emits a zero-length record; one would never
        // advance
        self.pos = if reclen == 0 { self.end } else { pos + reclen };
        Some(&buf[start..start + namlen])
    }
}

/// `open(".") + fcntl(F_GETPATH) + close`, which is how libc's
/// `getcwd(3)` reads it on Darwin.
#[inline]
pub(super) fn cwd(buf: &mut [u8; 4096]) -> Result<usize, Errno> {
    let fd = unsafe { open(c".".as_ptr().cast(), O_RDONLY) }?;
    if let Err(e) = unsafe { fcntl_getpath(fd, buf) } {
        let _ = close(fd);
        return Err(e);
    }
    let _ = close(fd);
    Ok(buf.iter().position(|&b| b == 0).unwrap_or(buf.len()))
}

// these libSystem names are reached only from `#[inline]` functions, so
// they land in the calling crate's object, not in every archive that
// carries this crate
unsafe extern "C" {
    fn _NSGetExecutablePath(buf: *mut c_char, size: *mut u32) -> i32;
    // the name libSystem exports the POSIX-conforming one under
    #[link_name = "realpath$DARWIN_EXTSN"]
    fn realpath(path: *const c_char, resolved: *mut c_char) -> *mut c_char;
    fn _dyld_get_image_vmaddr_slide(image_index: u32) -> isize;
    fn snprintf(buf: *mut c_char, n: usize, fmt: *const u8, ...) -> i32;
    fn system(cmd: *const c_char) -> i32;
}

#[inline]
pub(super) fn self_exe_path(buf: &mut [u8]) -> Option<usize> {
    let mut sz = buf.len() as u32;
    let rc = unsafe { _NSGetExecutablePath(buf.as_mut_ptr().cast(), &mut sz) };
    (rc == 0).then(|| buf.iter().position(|&b| b == 0).unwrap_or(buf.len()))
}

/// `_NSGetExecutablePath` names the file as it was executed; `realpath`
/// resolves it (its output buffer holds `PATH_MAX`, 1024 bytes).
#[inline]
pub(super) fn self_exe_realpath(buf: &mut [u8; 4096]) -> Option<usize> {
    let mut raw = [0u8; 4096];
    self_exe_path(&mut raw)?;
    let out = unsafe { realpath(raw.as_ptr().cast(), buf.as_mut_ptr().cast()) };
    (!out.is_null()).then(|| buf.iter().position(|&b| b == 0).unwrap_or(buf.len()))
}

/// The `atos` command line up to the PCs, naming the architecture the
/// program was built for.
#[cfg(target_arch = "aarch64")]
const ATOS_HEAD: &CStr = c"atos -o '%.*s' -arch arm64";
#[cfg(target_arch = "x86_64")]
const ATOS_HEAD: &CStr = c"atos -o '%.*s' -arch x86_64";

/// `atos -o <self> -arch <arch> <static PCs> 1>&2`, each PC less the
/// ASLR slide: `atos -l <slide>` has been unreliable on arm64. The path
/// is quoted with `'` and assumed not to hold one.
#[inline]
pub(super) unsafe fn write_backtrace(self_path: &[u8], frames: &[*mut c_void]) {
    let slide = unsafe { _dyld_get_image_vmaddr_slide(0) };
    let mut cmd = [0u8; 8192];
    let mut off: i32 = unsafe {
        snprintf(
            cmd.as_mut_ptr() as *mut c_char,
            cmd.len(),
            ATOS_HEAD.as_ptr().cast(),
            self_path.len() as i32,
            self_path.as_ptr(),
        )
    };
    if off < 0 {
        return;
    }
    for &f in frames.iter().skip(1) {
        if off as usize > cmd.len() - 32 {
            break;
        }
        let static_pc = (f as isize - slide) as usize;
        let r = unsafe {
            snprintf(
                cmd.as_mut_ptr().add(off as usize) as *mut c_char,
                cmd.len() - off as usize,
                c" 0x%lx".as_ptr().cast(),
                static_pc,
            )
        };
        if r < 0 {
            return;
        }
        off += r;
    }
    let _ = unsafe {
        snprintf(
            cmd.as_mut_ptr().add(off as usize) as *mut c_char,
            cmd.len() - off as usize,
            c" 1>&2".as_ptr().cast(),
        )
    };
    unsafe { system(cmd.as_ptr() as *const c_char) };
}

/// The start the kernel keeps as `kp_proc.p_starttime` in the process's
/// `kinfo_proc` (`sysctl` `kern.proc.pid.<pid>`).
#[inline]
pub(super) fn process_start_ms() -> Option<f64> {
    let pid = unsafe { syscall0(SYS_GETPID) };
    if pid <= 0 {
        return None;
    }
    let mib = [
        MIB_KERN_PROC_PID[0],
        MIB_KERN_PROC_PID[1],
        MIB_KERN_PROC_PID[2],
        pid as i32,
    ];
    let mut info = [0u8; KINFO_PROC_SIZE];
    let mut len: usize = KINFO_PROC_SIZE;
    let raw = unsafe {
        syscall6(
            SYS_SYSCTL,
            mib.as_ptr() as i64,
            mib.len() as i64,
            info.as_mut_ptr() as i64,
            &mut len as *mut usize as i64,
            0,
            0,
        )
    };
    if raw < 0 || len < 16 {
        return None;
    }
    let sec = i64::from_ne_bytes(info[0..8].try_into().ok()?);
    let usec = i32::from_ne_bytes(info[8..12].try_into().ok()?);
    (sec > 0).then(|| sec as f64 * 1000.0 + usec as f64 / 1000.0)
}

/// `__ulock_wait(UL_COMPARE_AND_WAIT, word, value, 0)`; a timeout of 0
/// waits forever. The result is not needed: the caller re-reads the
/// word either way.
#[inline]
pub(super) fn atomic_wait(word: &AtomicU32, value: u32) {
    // a four-argument call through the six-argument trampoline, so the
    // timeout lands in x3
    unsafe {
        syscall6(
            SYS_ULOCK_WAIT,
            UL_COMPARE_AND_WAIT as i64,
            word.as_ptr() as i64,
            value as i64,
            0,
            0,
            0,
        )
    };
}

/// `__ulock_wake(UL_COMPARE_AND_WAIT, word, 0)`.
#[inline]
pub(super) fn atomic_wake_one(word: &AtomicU32) {
    unsafe {
        syscall3(
            SYS_ULOCK_WAKE,
            UL_COMPARE_AND_WAIT as i64,
            word.as_ptr() as i64,
            0,
        )
    };
}

/// Darwin clamps an unlimited stack to its 64 MiB hard limit, so the
/// limit is the size.
#[inline]
pub(super) fn main_stack_size(limit: u64) -> u64 {
    limit
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A park with a 1 ms timeout on a word that matches returns: the
    /// call is reachable and the timeout lands in its argument.
    #[test]
    fn ulock_wait_with_brief_timeout_returns() {
        let state = AtomicU32::new(7);
        let _ = unsafe {
            syscall6(
                SYS_ULOCK_WAIT,
                UL_COMPARE_AND_WAIT as i64,
                state.as_ptr() as i64,
                7,
                1_000,
                0,
                0,
            )
        };
    }
}
