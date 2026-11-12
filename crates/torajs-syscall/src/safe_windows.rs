//! The POSIX-shaped wrappers on Windows, over kernel32.
//!
//! The calls keep the shape the runtime crates use on every target: a
//! descriptor is an `i32` (see [`crate::win32::handle`]), a path is a
//! NUL-terminated UTF-8 string, and a failure is the C runtime's
//! `errno` for the Win32 error.

use core::ffi::c_void;
use core::ptr;

use crate::sysno::*;
use crate::win32::*;

/// Raw `errno` value (positive, the C runtime's `<errno.h>`). Zero is
/// not a valid errno.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Errno(pub i32);

/// `write(fd, buf)` through `WriteFile`; a buffer past 4 GiB is
/// written in part, as a short write.
///
/// # Safety
///
/// `buf` must point to at least `buf.len()` valid bytes.
pub unsafe fn write(fd: i32, buf: &[u8]) -> Result<usize, Errno> {
    let len = u32::try_from(buf.len()).unwrap_or(u32::MAX);
    let mut done = 0u32;
    let ok = unsafe { WriteFile(handle(fd), buf.as_ptr(), len, &mut done, ptr::null_mut()) };
    check(ok).map(|()| done as usize)
}

/// `read(fd, buf)` through `ReadFile`; zero bytes means end of file,
/// which a pipe whose writer has gone also answers.
///
/// # Safety
///
/// `buf` must point to at least `buf.len()` writable bytes.
pub unsafe fn read(fd: i32, buf: &mut [u8]) -> Result<usize, Errno> {
    let len = u32::try_from(buf.len()).unwrap_or(u32::MAX);
    let mut done = 0u32;
    let ok = unsafe {
        ReadFile(
            handle(fd),
            buf.as_mut_ptr(),
            len,
            &mut done,
            ptr::null_mut(),
        )
    };
    if ok == 0 && unsafe { GetLastError() } == ERROR_BROKEN_PIPE {
        return Ok(0);
    }
    check(ok).map(|()| done as usize)
}

/// `close(fd)` through `CloseHandle`.
pub fn close(fd: i32) -> Result<(), Errno> {
    check(unsafe { CloseHandle(handle(fd)) })
}

/// The current process id.
pub fn getpid() -> i32 {
    unsafe { GetCurrentProcessId() as i32 }
}

/// `kill(pid, sig)`: signalling another process is not done yet, so
/// every call answers `ENOSYS`.
pub fn kill(_pid: i32, _sig: i32) -> Result<(), Errno> {
    Err(Errno(ENOSYS))
}

/// `exit(code)` through `ExitProcess`, which ends every thread.
pub fn exit(code: i32) -> ! {
    unsafe { ExitProcess(code as u32) }
}

/// Fresh zero-filled read-write memory: one reservation, committed
/// whole.
pub fn mmap_anon_rw(len: usize) -> Result<*mut u8, Errno> {
    let p = unsafe {
        VirtualAlloc(
            ptr::null_mut(),
            len,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        )
    };
    if p.is_null() {
        Err(last_errno())
    } else {
        Ok(p.cast())
    }
}

/// `munmap(addr, len)`. Windows frees a reservation only whole, so the
/// range is decommitted, and the reservation holding it is released
/// once none of it is committed any more: a mapping trimmed at both
/// ends and then unmapped in the middle is given back entirely.
///
/// # Safety
///
/// `addr .. addr + len` lies inside one mapping from [`mmap_anon_rw`],
/// and nothing in it is used afterwards.
pub unsafe fn munmap(addr: *mut u8, len: usize) -> Result<(), Errno> {
    check(unsafe { VirtualFree(addr.cast(), len, MEM_DECOMMIT) })?;
    let base = region(addr.cast())?.allocation_base;
    let mut at = base as usize;
    loop {
        let r = region(at as *const c_void)?;
        if r.allocation_base != base {
            break;
        }
        if r.state == MEM_COMMIT {
            return Ok(());
        }
        at += r.region_size;
    }
    check(unsafe { VirtualFree(base, 0, MEM_RELEASE) })
}

/// The pages around `addr` that share one state.
fn region(addr: *const c_void) -> Result<MemoryBasicInformation, Errno> {
    let mut info = core::mem::MaybeUninit::<MemoryBasicInformation>::uninit();
    let size = core::mem::size_of::<MemoryBasicInformation>();
    if unsafe { VirtualQuery(addr, info.as_mut_ptr(), size) } == 0 {
        return Err(last_errno());
    }
    Ok(unsafe { info.assume_init() })
}

/// `madvise(addr, len, advice)`, the advice a `VirtualAlloc` allocation
/// type applied to the committed range ([`MEM_RESET`]).
///
/// # Safety
///
/// `addr .. addr + len` lies inside a mapping this process owns, and
/// with `MEM_RESET` nothing live sits in it.
pub unsafe fn madvise(addr: *mut u8, len: usize, advice: i32) -> Result<(), Errno> {
    let p = unsafe { VirtualAlloc(addr.cast(), len, advice as u32, PAGE_NOACCESS) };
    if p.is_null() {
        Err(last_errno())
    } else {
        Ok(())
    }
}

/// The size of the file open on `fd`.
pub fn fstat_size(fd: i32) -> Result<i64, Errno> {
    let mut size = 0i64;
    check(unsafe { GetFileSizeEx(handle(fd), &mut size) }).map(|()| size)
}

/// `open(path, flags)`.
///
/// # Safety
///
/// `path` must point to a NUL-terminated string.
pub unsafe fn open(path: *const u8, flags: i32) -> Result<i32, Errno> {
    unsafe { open_mode(path, flags, 0o666) }
}

/// `open(path, flags, mode)` through `CreateFileW`. Directories open
/// too; `O_APPEND` asks for append access alone, so every write lands
/// at the end; a created file whose `mode` lacks the owner's write bit
/// is read-only, as the C runtime's `_wopen` makes it.
///
/// # Safety
///
/// `path` must point to a NUL-terminated string.
pub unsafe fn open_mode(path: *const u8, flags: i32, mode: i32) -> Result<i32, Errno> {
    let read = if flags & 0x3 == O_WRONLY {
        0
    } else {
        GENERIC_READ
    };
    let write = match (flags & 0x3, flags & O_APPEND != 0) {
        (O_RDONLY, _) => 0,
        (_, true) => FILE_GENERIC_WRITE & !FILE_WRITE_DATA,
        (_, false) => GENERIC_WRITE,
    };
    let disposition = match (flags & O_CREAT != 0, flags & O_TRUNC != 0) {
        (true, true) => CREATE_ALWAYS,
        (true, false) => OPEN_ALWAYS,
        (false, true) => TRUNCATE_EXISTING,
        (false, false) => OPEN_EXISTING,
    };
    let attributes = if flags & O_CREAT != 0 && mode & 0o200 == 0 {
        FILE_ATTRIBUTE_READONLY
    } else {
        FILE_ATTRIBUTE_NORMAL
    };
    let name = unsafe { wide_path(path, &[]) }?;
    let h = unsafe {
        CreateFileW(
            name.as_ptr(),
            read | write,
            FILE_SHARE_ALL,
            ptr::null(),
            disposition,
            attributes | FILE_FLAG_BACKUP_SEMANTICS,
            0,
        )
    };
    if h == INVALID_HANDLE {
        return Err(last_errno());
    }
    fd_of(h)
}

/// Reading a symbolic link's target is not done on Windows yet.
///
/// # Safety
///
/// `path` must point to a NUL-terminated string.
pub unsafe fn readlink(_path: *const u8, _buf: &mut [u8]) -> Result<usize, Errno> {
    Err(Errno(ENOSYS))
}

/// Fill `buf` with random bytes from the system generator, at most 256
/// as `getentropy(3)` takes.
///
/// # Safety
///
/// `buf` must point to at least `buf.len()` writable bytes.
pub unsafe fn getentropy(buf: &mut [u8]) -> Result<(), Errno> {
    // bcryptprimitives has no import library to name, as std's own
    // import of the same entry notes
    #[link(name = "bcryptprimitives", kind = "raw-dylib")]
    unsafe extern "system" {
        fn ProcessPrng(data: *mut u8, len: usize) -> i32;
    }
    if buf.len() > 256 {
        return Err(Errno(EIO));
    }
    unsafe { ProcessPrng(buf.as_mut_ptr(), buf.len()) };
    Ok(())
}

/// The wall clock as seconds and microseconds since the UNIX epoch.
pub fn gettimeofday() -> Result<(i64, i32), Errno> {
    let mut ft = FileTime::default();
    unsafe { GetSystemTimePreciseAsFileTime(&mut ft) };
    let us = (ft.ticks() as i64 - UNIX_EPOCH_TICKS as i64) / 10;
    Ok((us.div_euclid(1_000_000), us.rem_euclid(1_000_000) as i32))
}

/// `unlink(path)` through `DeleteFileW`.
///
/// # Safety
///
/// `path` must point to a NUL-terminated string.
pub unsafe fn unlink(path: *const u8) -> Result<(), Errno> {
    let name = unsafe { wide_path(path, &[]) }?;
    check(unsafe { DeleteFileW(name.as_ptr()) })
}

/// `access(path, mode)` from the file's attributes: it exists, and
/// with `W_OK` (2) it is a directory or not read-only, as the C
/// runtime's `_waccess` reads them.
///
/// # Safety
///
/// `path` must point to a NUL-terminated string.
pub unsafe fn access(path: *const u8, mode: i32) -> Result<(), Errno> {
    let name = unsafe { wide_path(path, &[]) }?;
    let attributes = unsafe { GetFileAttributesW(name.as_ptr()) };
    if attributes == INVALID_FILE_ATTRIBUTES {
        return Err(last_errno());
    }
    let read_only =
        attributes & FILE_ATTRIBUTE_READONLY != 0 && attributes & FILE_ATTRIBUTE_DIRECTORY == 0;
    if mode & 2 != 0 && read_only {
        return Err(Errno(EACCES));
    }
    Ok(())
}

/// `mkdir(path)` through `CreateDirectoryW`; Windows has no mode to
/// give it.
///
/// # Safety
///
/// `path` must point to a NUL-terminated string.
pub unsafe fn mkdir(path: *const u8, _mode: i32) -> Result<(), Errno> {
    let name = unsafe { wide_path(path, &[]) }?;
    check(unsafe { CreateDirectoryW(name.as_ptr(), ptr::null()) })
}

/// `rmdir(path)` through `RemoveDirectoryW`.
///
/// # Safety
///
/// `path` must point to a NUL-terminated string.
pub unsafe fn rmdir(path: *const u8) -> Result<(), Errno> {
    let name = unsafe { wide_path(path, &[]) }?;
    check(unsafe { RemoveDirectoryW(name.as_ptr()) })
}

/// The size of the file at `path`, 0 for a directory.
///
/// # Safety
///
/// `path` must point to a NUL-terminated string.
pub unsafe fn stat_size(path: *const u8) -> Result<i64, Errno> {
    let name = unsafe { wide_path(path, &[]) }?;
    let mut info = FileAttributeData::default();
    check(unsafe { GetFileAttributesExW(name.as_ptr(), 0, &mut info) })?;
    Ok(((u64::from(info.size_high) << 32) | u64::from(info.size_low)) as i64)
}

/// The size in bytes of the calling thread's stack: from the main
/// thread, the reserve the image asked for.
pub fn stack_limit() -> Result<u64, Errno> {
    let (mut low, mut high) = (0usize, 0usize);
    unsafe { GetCurrentThreadStackLimits(&mut low, &mut high) };
    Ok((high - low) as u64)
}
