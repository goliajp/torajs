//! The Windows half of the host facilities, over kernel32. Directories
//! are listed with `FindFirstFileW` / `FindNextFileW`, released pages
//! are reset in place, threads park with `WaitOnAddress`, and the
//! executable's path, the working directory and the process's start
//! come from their own calls. No HTTP client is reached yet.

use core::ffi::c_void;
use core::sync::atomic::AtomicU32;

use crate::host::{HttpError, HttpRequest, HttpResponse};
use crate::safe::{Errno, write};
use crate::sysno::*;
use crate::win32::*;

/// `process.platform`.
pub const PLATFORM: &str = "win32";

/// `MEM_RESET` keeps the pages mapped and lets the system drop their
/// contents; they read back as their old bytes or as zeros, and no
/// call is due before writing them again.
pub(super) const RELEASE_PAGES_ADVICE: i32 = MEM_RESET;
pub(super) const REUSE_PAGES_ADVICE: Option<i32> = None;

/// A directory open for listing. `FindFirstFileW` answers the first
/// entry with the handle, and an entry that did not fit a batch waits
/// in `pending` for the next.
pub struct ReadDir {
    find: Handle,
    pending: Option<FindData>,
}

#[inline]
pub(super) unsafe fn readdir(path: *const u8) -> Result<ReadDir, Errno> {
    let pattern = unsafe { wide_path(path, &[u16::from(b'\\'), u16::from(b'*')]) }?;
    let mut data = core::mem::MaybeUninit::<FindData>::uninit();
    let find = unsafe { FindFirstFileW(pattern.as_ptr(), data.as_mut_ptr()) };
    if find != INVALID_HANDLE {
        return Ok(ReadDir {
            find,
            pending: Some(unsafe { data.assume_init() }),
        });
    }
    // the root of an empty drive lists nothing, not even `.`
    match unsafe { GetLastError() } {
        ERROR_FILE_NOT_FOUND => Ok(ReadDir {
            find: INVALID_HANDLE,
            pending: None,
        }),
        e => Err(Errno(errno_of(e))),
    }
}

impl ReadDir {
    /// Read the next batch of names into `buf`, `None` once the listing
    /// is done. `.` and `..` are listed like any entry. Each name is
    /// stored as its UTF-8 length (two bytes) and its bytes; `EINVAL`
    /// when `buf` cannot hold even one.
    #[inline]
    pub fn next_batch<'b>(&mut self, buf: &'b mut [u8]) -> Result<Option<DirNames<'b>>, Errno> {
        let mut end = 0;
        while let Some(entry) = self.pending.take() {
            let name = until_nul(&entry.file_name);
            match buf
                .get_mut(end + 2..)
                .and_then(|rest| utf8_into(name, rest))
            {
                Some(n) => {
                    buf[end..end + 2].copy_from_slice(&(n as u16).to_ne_bytes());
                    end += 2 + n;
                }
                None if end == 0 => {
                    self.pending = Some(entry);
                    return Err(Errno(EINVAL));
                }
                None => {
                    self.pending = Some(entry);
                    break;
                }
            }
            self.pending = self.next_entry()?;
        }
        Ok((end != 0).then_some(DirNames { buf, end, pos: 0 }))
    }

    fn next_entry(&mut self) -> Result<Option<FindData>, Errno> {
        let mut data = core::mem::MaybeUninit::<FindData>::uninit();
        if unsafe { FindNextFileW(self.find, data.as_mut_ptr()) } != 0 {
            return Ok(Some(unsafe { data.assume_init() }));
        }
        match unsafe { GetLastError() } {
            ERROR_NO_MORE_FILES => Ok(None),
            e => Err(Errno(errno_of(e))),
        }
    }

    /// Close the directory.
    #[inline]
    pub fn close(self) -> Result<(), Errno> {
        if self.find == INVALID_HANDLE {
            return Ok(());
        }
        check(unsafe { FindClose(self.find) })
    }
}

/// The names in one batch, each its two-byte length and its bytes.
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
        let n = u16::from_ne_bytes([buf[pos], buf[pos + 1]]) as usize;
        self.pos = pos + 2 + n;
        Some(&buf[pos + 2..pos + 2 + n])
    }
}

/// `GetCurrentDirectoryW`, as UTF-8.
#[inline]
pub(super) fn cwd(buf: &mut [u8; 4096]) -> Result<usize, Errno> {
    let mut w = [0u16; 4096];
    let n = unsafe { GetCurrentDirectoryW(w.len() as u32, w.as_mut_ptr()) } as usize;
    if n == 0 {
        return Err(last_errno());
    }
    if n >= w.len() {
        return Err(Errno(ENAMETOOLONG));
    }
    utf8_into(&w[..n], buf).ok_or(Errno(ENAMETOOLONG))
}

/// `GetModuleFileNameW` of the executable, as UTF-8 with a NUL; a path
/// longer than `buf` holds is refused.
#[inline]
pub(super) fn self_exe_path(buf: &mut [u8]) -> Option<usize> {
    let mut w = [0u16; 4096];
    let n = unsafe { GetModuleFileNameW(0, w.as_mut_ptr(), w.len() as u32) } as usize;
    if n == 0 || n >= w.len() {
        return None;
    }
    let last = buf.len().checked_sub(1)?;
    let len = utf8_into(&w[..n], &mut buf[..last])?;
    buf[len] = 0;
    Some(len)
}

/// The canonical path takes `GetFinalPathNameByHandleW`, which is not
/// among the imports yet: the host does not answer.
#[inline]
pub(super) fn self_exe_realpath(_buf: &mut [u8; 4096]) -> Option<usize> {
    None
}

/// Each return address as its offset into the executable, one per
/// line, for a symbolizer reading the image to resolve.
#[inline]
pub(super) unsafe fn write_backtrace(self_path: &[u8], frames: &[*mut c_void]) {
    let base = unsafe { GetModuleHandleW(core::ptr::null()) } as usize;
    for &f in frames.iter().skip(1) {
        let mut hex = [0u8; 18];
        write_all_stderr(b"  ");
        write_all_stderr(self_path);
        write_all_stderr(b"+");
        write_all_stderr(hex_addr((f as usize).wrapping_sub(base), &mut hex));
        write_all_stderr(b"\n");
    }
}

/// Write all of `buf` to stderr, giving up at the first failed or empty
/// write.
#[inline]
fn write_all_stderr(mut buf: &[u8]) {
    while !buf.is_empty() {
        match unsafe { write(STDERR_FD, buf) } {
            Ok(w) if w > 0 => buf = &buf[w..],
            _ => return,
        }
    }
}

/// `0x` and the lower-case hex digits of `v`, without leading zeros.
#[inline]
fn hex_addr(v: usize, buf: &mut [u8; 18]) -> &[u8] {
    let (mut at, mut v) = (buf.len(), v);
    loop {
        at -= 1;
        buf[at] = b"0123456789abcdef"[v & 0xf];
        v >>= 4;
        if v == 0 {
            break;
        }
    }
    at -= 2;
    buf[at..at + 2].copy_from_slice(b"0x");
    &buf[at..]
}

/// The creation time `GetProcessTimes` reports.
#[inline]
pub(super) fn process_start_ms() -> Option<f64> {
    let mut t = [FileTime::default(); 4];
    let [creation, exit, kernel, user] = &mut t;
    let ok = unsafe { GetProcessTimes(GetCurrentProcess(), creation, exit, kernel, user) };
    if ok == 0 {
        return None;
    }
    let ticks = t[0].ticks().checked_sub(UNIX_EPOCH_TICKS)?;
    Some(ticks as f64 / 10_000.0)
}

// std imports these the same way: the API set has no import library in
// every toolchain
#[link(name = "api-ms-win-core-synch-l1-2-0", kind = "raw-dylib")]
unsafe extern "system" {
    fn WaitOnAddress(addr: *const c_void, compare: *const c_void, size: usize, ms: u32) -> i32;
    fn WakeByAddressSingle(addr: *const c_void);
}

/// `WaitOnAddress` with no timeout, the same compare-and-wait contract
/// as `futex(FUTEX_WAIT)`. The result is not needed: the caller
/// re-reads the word either way.
#[inline]
pub(super) fn atomic_wait(word: &AtomicU32, value: u32) {
    unsafe {
        WaitOnAddress(
            word.as_ptr().cast(),
            (&value as *const u32).cast(),
            4,
            u32::MAX,
        )
    };
}

/// `WakeByAddressSingle`.
#[inline]
pub(super) fn atomic_wake_one(word: &AtomicU32) {
    unsafe { WakeByAddressSingle(word.as_ptr().cast()) };
}

/// The main thread's stack is the reserve the image asked for.
#[inline]
pub(super) fn main_stack_size(limit: u64) -> u64 {
    limit
}

/// Windows gives the runtime no HTTP client yet.
#[inline]
pub(super) fn http_send(_req: &HttpRequest<'_>, _resp: &mut HttpResponse) -> Result<(), HttpError> {
    Err(HttpError::NoClient)
}
