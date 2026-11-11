//! The Linux half of the host facilities. Linux has a `getcwd`
//! syscall, lists directories through `getdents64`, drops released
//! pages with no call due before reuse, parks threads with `futex`,
//! and keeps the executable's path and the process's start under
//! `/proc/self`. No libc is reached: the static target links none.

use core::ffi::c_void;
use core::sync::atomic::AtomicU32;

use crate::arch::{syscall3, syscall6};
use crate::host::{HttpError, HttpRequest, HttpResponse};
use crate::safe::{Errno, close, getcwd, getdents64, open, readlink, write};
use crate::sysno::*;

/// `process.platform`.
pub const PLATFORM: &str = "linux";

/// Linux has no reusable / reuse pair: `MADV_DONTNEED` drops the pages
/// at once and the next write faults in zeros, and no call is needed
/// before writing them again.
pub(super) const RELEASE_PAGES_ADVICE: i32 = MADV_DONTNEED;
pub(super) const REUSE_PAGES_ADVICE: Option<i32> = None;

/// A directory open for listing; the listing position lives in the
/// descriptor.
pub struct ReadDir {
    fd: i32,
}

#[inline]
pub(super) unsafe fn readdir(path: *const u8) -> Result<ReadDir, Errno> {
    let fd = unsafe { open(path, O_RDONLY) }?;
    Ok(ReadDir { fd })
}

impl ReadDir {
    /// Read the next batch of entries into `buf`, `None` once the
    /// listing is done. `.` and `..` are listed like any entry.
    #[inline]
    pub fn next_batch<'b>(&mut self, buf: &'b mut [u8]) -> Result<Option<DirNames<'b>>, Errno> {
        let end = unsafe { getdents64(self.fd, buf) }?;
        Ok((end != 0).then_some(DirNames { buf, end, pos: 0 }))
    }

    /// Close the directory.
    #[inline]
    pub fn close(self) -> Result<(), Errno> {
        close(self.fd)
    }
}

/// The names in one batch of `struct linux_dirent64` records: there is
/// no name-length field, a name ends at its NUL inside the record.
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
        let at = pos + DIRENT_D_RECLEN_OFFSET;
        let reclen = u16::from_ne_bytes([buf[at], buf[at + 1]]) as usize;
        // the kernel never emits a record too short for a name; a zero
        // one would loop forever
        if reclen <= DIRENT_D_NAME_OFFSET {
            self.pos = self.end;
            return None;
        }
        self.pos = pos + reclen;
        let field = &buf[pos + DIRENT_D_NAME_OFFSET..pos + reclen];
        Some(&field[..field.iter().position(|&b| b == 0).unwrap_or(field.len())])
    }
}

/// The `getcwd` syscall, whose length counts the trailing NUL.
#[inline]
pub(super) fn cwd(buf: &mut [u8; 4096]) -> Result<usize, Errno> {
    unsafe { getcwd(buf) }.map(|n| n.saturating_sub(1))
}

/// The `/proc/self/exe` link, read into all of `buf` but its last byte,
/// which takes the NUL.
#[inline]
pub(super) fn self_exe_path(buf: &mut [u8]) -> Option<usize> {
    let last = buf.len() - 1;
    match unsafe { readlink(c"/proc/self/exe".as_ptr().cast(), &mut buf[..last]) } {
        Ok(n) if n > 0 => {
            buf[n] = 0;
            Some(n)
        }
        _ => None,
    }
}

/// The kernel keeps `/proc/self/exe` canonical already.
#[inline]
pub(super) fn self_exe_realpath(buf: &mut [u8; 4096]) -> Option<usize> {
    self_exe_path(buf)
}

/// Raw PCs, one per line with the executable named, for
/// `addr2line -e <self_path> <pc>` to resolve.
#[inline]
pub(super) unsafe fn write_backtrace(self_path: &[u8], frames: &[*mut c_void]) {
    for &f in frames.iter().skip(1) {
        let mut hex = [0u8; 18];
        write_all_stderr(b"  ");
        write_all_stderr(hex_addr(f as usize, &mut hex));
        write_all_stderr(b" (in ");
        write_all_stderr(self_path);
        write_all_stderr(b")\n");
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

/// `/proc/self/stat` field 22 holds the start in `USER_HZ` ticks since
/// boot on the boot-time clock; the wall clock minus the boot-time
/// clock is the boot's wall-clock time.
#[inline]
pub(super) fn process_start_ms() -> Option<f64> {
    let fd = unsafe { open(c"/proc/self/stat".as_ptr().cast(), O_RDONLY) }.ok()?;
    let mut buf = [0u8; 1024];
    let n = unsafe { crate::read(fd, &mut buf) };
    let _ = close(fd);
    let stat = &buf[..n.ok()?];
    // field 2, the command name, may itself hold spaces and parens; the
    // fields after the last `)` are numbers, the first of them field 3
    let rest = &stat[stat.iter().rposition(|&b| b == b')')? + 2..];
    let field = rest.split(|&b| b == b' ').nth(22 - 3)?;
    let mut ticks = 0u64;
    for &d in field {
        if !d.is_ascii_digit() {
            return None;
        }
        ticks = ticks.checked_mul(10)?.checked_add(u64::from(d - b'0'))?;
    }
    // no process starts at the boot instant: a zero start is the kernel
    // not answering, as qemu-user's synthesized /proc/self/stat does
    if ticks == 0 {
        return None;
    }
    let boot_ms = clock_ms(CLOCK_REALTIME)? - clock_ms(CLOCK_BOOTTIME)?;
    Some(boot_ms + ticks as f64 * 1000.0 / USER_HZ as f64)
}

#[inline]
fn clock_ms(clock: i32) -> Option<f64> {
    let mut ts = [0i64; 2];
    let raw = unsafe { syscall3(SYS_CLOCK_GETTIME, clock as i64, ts.as_mut_ptr() as i64, 0) };
    (raw == 0).then(|| ts[0] as f64 * 1000.0 + ts[1] as f64 / 1_000_000.0)
}

/// `futex(FUTEX_WAIT_PRIVATE)`, the same compare-and-wait contract as
/// Darwin's `__ulock_wait(UL_COMPARE_AND_WAIT)`; a null timeout waits
/// forever. The result is not needed: the caller re-reads the word
/// either way.
#[inline]
pub(super) fn atomic_wait(word: &AtomicU32, value: u32) {
    unsafe {
        syscall6(
            SYS_FUTEX,
            word.as_ptr() as i64,
            (FUTEX_WAIT | FUTEX_PRIVATE_FLAG) as i64,
            value as i64,
            0,
            0,
            0,
        )
    };
}

/// `futex(FUTEX_WAKE_PRIVATE)` for one waiter.
#[inline]
pub(super) fn atomic_wake_one(word: &AtomicU32) {
    unsafe {
        syscall6(
            SYS_FUTEX,
            word.as_ptr() as i64,
            (FUTEX_WAKE | FUTEX_PRIVATE_FLAG) as i64,
            1,
            0,
            0,
            0,
        )
    };
}

/// The stack an unlimited `RLIMIT_STACK` (`RLIM_INFINITY`) is taken to
/// leave: the kernel then grows the main stack with no set end, while
/// qemu-user maps its guest stack at a fixed 8 MiB whatever the limit
/// says. 8 MiB is the default limit of both; a size read too small
/// makes a stack floor derived from it too high, which only defers
/// early.
const UNLIMITED_STACK: u64 = 8 << 20;

#[inline]
pub(super) fn main_stack_size(limit: u64) -> u64 {
    if limit == u64::MAX {
        UNLIMITED_STACK
    } else {
        limit
    }
}

/// Linux gives the runtime no HTTP client.
#[inline]
pub(super) fn http_send(_req: &HttpRequest<'_>, _resp: &mut HttpResponse) -> Result<(), HttpError> {
    Err(HttpError::NoClient)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_addr_spells_the_address() {
        let mut b = [0u8; 18];
        assert_eq!(hex_addr(0, &mut b), b"0x0");
        assert_eq!(hex_addr(0x40_1a2f, &mut b), b"0x401a2f");
        assert_eq!(hex_addr(usize::MAX, &mut b), b"0xffffffffffffffff");
    }
}
