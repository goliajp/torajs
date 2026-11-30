//! The kernel32 entries the Windows runtime calls, and the conversions
//! every wrapper over them shares: a descriptor to its handle, a path
//! to UTF-16, and a Win32 error to an `errno`.
//!
//! Imports go through kernel32's import library, as std's do; no call
//! reaches ntdll directly.

use core::ffi::c_void;

use crate::safe::Errno;
use crate::sysno::*;

/// `HANDLE`.
pub(crate) type Handle = isize;

/// `INVALID_HANDLE_VALUE`.
pub(crate) const INVALID_HANDLE: Handle = -1;

/// `FILETIME`, two halves so it keeps the 4-byte alignment the Win32
/// structs embedding it assume.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct FileTime {
    low: u32,
    high: u32,
}

impl FileTime {
    /// The 100 ns intervals since 1601-01-01 UTC.
    pub(crate) fn ticks(self) -> u64 {
        (u64::from(self.high) << 32) | u64::from(self.low)
    }
}

/// The 100 ns intervals between 1601-01-01 and 1970-01-01.
pub(crate) const UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;

/// `WIN32_FILE_ATTRIBUTE_DATA`.
#[repr(C)]
#[derive(Default)]
pub(crate) struct FileAttributeData {
    pub(crate) attributes: u32,
    pub(crate) creation: FileTime,
    pub(crate) last_access: FileTime,
    pub(crate) last_write: FileTime,
    pub(crate) size_high: u32,
    pub(crate) size_low: u32,
}

/// `WIN32_FIND_DATAW`.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct FindData {
    pub(crate) attributes: u32,
    pub(crate) creation: FileTime,
    pub(crate) last_access: FileTime,
    pub(crate) last_write: FileTime,
    pub(crate) size_high: u32,
    pub(crate) size_low: u32,
    pub(crate) reserved: [u32; 2],
    pub(crate) file_name: [u16; 260],
    pub(crate) alternate_file_name: [u16; 14],
}

/// `MEMORY_BASIC_INFORMATION` on a 64-bit target.
#[repr(C)]
pub(crate) struct MemoryBasicInformation {
    pub(crate) base_address: *mut c_void,
    pub(crate) allocation_base: *mut c_void,
    pub(crate) allocation_protect: u32,
    pub(crate) partition_id: u16,
    pub(crate) region_size: usize,
    pub(crate) state: u32,
    pub(crate) protect: u32,
    pub(crate) kind: u32,
}

pub(crate) const STD_INPUT_HANDLE: u32 = -10i32 as u32;
pub(crate) const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
pub(crate) const STD_ERROR_HANDLE: u32 = -12i32 as u32;

pub(crate) const GENERIC_READ: u32 = 0x8000_0000;
pub(crate) const GENERIC_WRITE: u32 = 0x4000_0000;
pub(crate) const FILE_GENERIC_WRITE: u32 = 0x0012_0116;
pub(crate) const FILE_WRITE_DATA: u32 = 0x0002;
pub(crate) const FILE_SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;
pub(crate) const CREATE_ALWAYS: u32 = 2;
pub(crate) const OPEN_EXISTING: u32 = 3;
pub(crate) const OPEN_ALWAYS: u32 = 4;
pub(crate) const TRUNCATE_EXISTING: u32 = 5;
pub(crate) const FILE_ATTRIBUTE_READONLY: u32 = 0x01;
pub(crate) const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
pub(crate) const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
pub(crate) const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
pub(crate) const INVALID_FILE_ATTRIBUTES: u32 = u32::MAX;

pub(crate) const MEM_COMMIT: u32 = 0x1000;
pub(crate) const MEM_RESERVE: u32 = 0x2000;
pub(crate) const MEM_DECOMMIT: u32 = 0x4000;
pub(crate) const MEM_RELEASE: u32 = 0x8000;
pub(crate) const PAGE_NOACCESS: u32 = 0x01;
pub(crate) const PAGE_READWRITE: u32 = 0x04;

pub(crate) const CREATE_WAITABLE_TIMER_HIGH_RESOLUTION: u32 = 0x2;
pub(crate) const TIMER_ALL_ACCESS: u32 = 0x001F_0003;
pub(crate) const INFINITE: u32 = u32::MAX;
pub(crate) const WAIT_OBJECT_0: u32 = 0;

pub(crate) const ERROR_FILE_NOT_FOUND: u32 = 2;
pub(crate) const ERROR_NO_MORE_FILES: u32 = 18;
pub(crate) const ERROR_BROKEN_PIPE: u32 = 109;

#[link(name = "kernel32")]
unsafe extern "system" {
    pub(crate) fn GetLastError() -> u32;
    pub(crate) fn GetStdHandle(which: u32) -> Handle;
    pub(crate) fn WriteFile(
        file: Handle,
        buf: *const u8,
        len: u32,
        written: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
    pub(crate) fn ReadFile(
        file: Handle,
        buf: *mut u8,
        len: u32,
        read: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
    pub(crate) fn CloseHandle(object: Handle) -> i32;
    pub(crate) fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        security: *const c_void,
        disposition: u32,
        flags: u32,
        template: Handle,
    ) -> Handle;
    pub(crate) fn GetFileSizeEx(file: Handle, size: *mut i64) -> i32;
    pub(crate) fn GetFileAttributesW(name: *const u16) -> u32;
    pub(crate) fn GetFileAttributesExW(
        name: *const u16,
        level: i32,
        info: *mut FileAttributeData,
    ) -> i32;
    pub(crate) fn DeleteFileW(name: *const u16) -> i32;
    pub(crate) fn CreateDirectoryW(name: *const u16, security: *const c_void) -> i32;
    pub(crate) fn RemoveDirectoryW(name: *const u16) -> i32;
    pub(crate) fn GetCurrentDirectoryW(len: u32, buf: *mut u16) -> u32;
    pub(crate) fn GetModuleFileNameW(module: Handle, buf: *mut u16, len: u32) -> u32;
    pub(crate) fn GetModuleHandleW(name: *const u16) -> Handle;
    pub(crate) fn FindFirstFileW(pattern: *const u16, data: *mut FindData) -> Handle;
    pub(crate) fn FindNextFileW(find: Handle, data: *mut FindData) -> i32;
    pub(crate) fn FindClose(find: Handle) -> i32;
    pub(crate) fn VirtualAlloc(
        addr: *mut c_void,
        len: usize,
        kind: u32,
        protect: u32,
    ) -> *mut c_void;
    pub(crate) fn VirtualFree(addr: *mut c_void, len: usize, kind: u32) -> i32;
    pub(crate) fn VirtualQuery(
        addr: *const c_void,
        info: *mut MemoryBasicInformation,
        len: usize,
    ) -> usize;
    pub(crate) fn ExitProcess(code: u32) -> !;
    pub(crate) fn GetCurrentProcess() -> Handle;
    pub(crate) fn GetCurrentProcessId() -> u32;
    pub(crate) fn GetProcessTimes(
        process: Handle,
        creation: *mut FileTime,
        exit: *mut FileTime,
        kernel: *mut FileTime,
        user: *mut FileTime,
    ) -> i32;
    pub(crate) fn GetSystemTimePreciseAsFileTime(time: *mut FileTime);
    pub(crate) fn QueryPerformanceCounter(count: *mut i64) -> i32;
    pub(crate) fn QueryPerformanceFrequency(freq: *mut i64) -> i32;
    pub(crate) fn GetCurrentThreadStackLimits(low: *mut usize, high: *mut usize);
    pub(crate) fn RtlCaptureStackBackTrace(
        skip: u32,
        count: u32,
        frames: *mut *mut c_void,
        hash: *mut u32,
    ) -> u16;
    pub(crate) fn GetActiveProcessorCount(group: u16) -> u32;
    pub(crate) fn GetTickCount64() -> u64;
    pub(crate) fn CreateWaitableTimerExW(
        security: *const c_void,
        name: *const u16,
        flags: u32,
        access: u32,
    ) -> Handle;
    pub(crate) fn SetWaitableTimer(
        timer: Handle,
        due: *const i64,
        period: i32,
        completion: *const c_void,
        arg: *const c_void,
        resume: i32,
    ) -> i32;
    pub(crate) fn WaitForSingleObject(object: Handle, ms: u32) -> u32;
    pub(crate) fn Sleep(ms: u32);
}

/// The `errno` the C runtime's `_dosmaperr` gives a Win32 error;
/// what it does not list is `EINVAL`.
pub(crate) fn errno_of(error: u32) -> i32 {
    match error {
        2 | 3 | 15 | 18 | 53 | 67 | 161 | 206 => ENOENT,
        4 => EMFILE,
        5 | 16 | 19..=36 | 65 | 82 | 83 | 108 | 132 | 158 | 167 => EACCES,
        6 | 114 | 130 => EBADF,
        7..=9 | 1816 => ENOMEM,
        10 => E2BIG,
        11 | 188..=202 => ENOEXEC,
        17 => EXDEV,
        80 | 183 => EEXIST,
        89 | 164 | 215 => EAGAIN,
        109 => EPIPE,
        112 => ENOSPC,
        128 | 129 => ECHILD,
        145 => ENOTEMPTY,
        _ => EINVAL,
    }
}

/// The `errno` for the calling thread's last Win32 error.
pub(crate) fn last_errno() -> Errno {
    Errno(errno_of(unsafe { GetLastError() }))
}

/// `Ok(())` when a `BOOL` result is nonzero, the last error otherwise.
pub(crate) fn check(ok: i32) -> Result<(), Errno> {
    if ok != 0 { Ok(()) } else { Err(last_errno()) }
}

/// The handle behind descriptor `fd`. 0, 1 and 2 are the standard
/// handles; any other descriptor is a handle's value, which Windows
/// keeps within 32 bits so that it survives truncation to a 32-bit
/// process and sign extension back. A real handle is a nonzero
/// multiple of 4, so it never reads as 0, 1 or 2.
pub(crate) fn handle(fd: i32) -> Handle {
    match fd {
        STDIN_FD => unsafe { GetStdHandle(STD_INPUT_HANDLE) },
        STDOUT_FD => unsafe { GetStdHandle(STD_OUTPUT_HANDLE) },
        STDERR_FD => unsafe { GetStdHandle(STD_ERROR_HANDLE) },
        _ => fd as Handle,
    }
}

/// The descriptor naming handle `h`.
pub(crate) fn fd_of(h: Handle) -> Result<i32, Errno> {
    let fd = h as i32;
    if fd as Handle != h || matches!(fd, STDIN_FD | STDOUT_FD | STDERR_FD) {
        unsafe { CloseHandle(h) };
        return Err(Errno(EMFILE));
    }
    Ok(fd)
}

/// The UTF-16 form of the NUL-terminated UTF-8 `path`, followed by
/// `tail` and a NUL; `EINVAL` when `path` is not UTF-8.
///
/// # Safety
///
/// `path` must point to a NUL-terminated string.
pub(crate) unsafe fn wide_path(path: *const u8, tail: &[u16]) -> Result<Vec<u16>, Errno> {
    let bytes = unsafe { core::ffi::CStr::from_ptr(path.cast()) }.to_bytes();
    let text = core::str::from_utf8(bytes).map_err(|_| Errno(EINVAL))?;
    let mut w: Vec<u16> = text.encode_utf16().collect();
    w.extend_from_slice(tail);
    w.push(0);
    Ok(w)
}

/// Write `w` into `out` as UTF-8, an unpaired surrogate as U+FFFD, and
/// answer the length; `None` when it does not fit.
pub(crate) fn utf8_into(w: &[u16], out: &mut [u8]) -> Option<usize> {
    let mut n = 0;
    for c in char::decode_utf16(w.iter().copied()) {
        let c = c.unwrap_or(char::REPLACEMENT_CHARACTER);
        let len = c.len_utf8();
        c.encode_utf8(out.get_mut(n..n + len)?);
        n += len;
    }
    Some(n)
}

/// The units of `w` before its first NUL.
pub(crate) fn until_nul(w: &[u16]) -> &[u16] {
    &w[..w.iter().position(|&u| u == 0).unwrap_or(w.len())]
}
