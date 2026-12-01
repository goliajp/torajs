//! The few libc entry points the runtime reaches on the static Linux
//! target, where nothing else defines them: std's outline-atomics probe
//! (`std_detect`, run from its `.init_array`) asks `getauxval` for the
//! CPU's hardware capabilities and falls back to reading
//! `/proc/self/auxv` through `open` / `read` / `close`; std's stderr,
//! `torajs-process` and the fatal-error reporter write through `write`,
//! leave through `exit` and find the executable through `readlink`; a
//! `thread_local!` that needs dropping registers its drop through the
//! `pthread_key_*` calls, served by [`crate::pthread_key`]; and std's
//! fatal paths end through `abort` and name an OS error through
//! `__xpg_strerror_r`.
//!
//! These carry their libc names on purpose. A static Linux executable
//! links no libc, so the runtime is the one place they can come from;
//! the Mach-O build, which links libSystem, compiles none of this.
//! Each answers as musl does: a failed call returns `-1` and leaves the
//! kernel's error number in the calling thread's `errno`, which std
//! reads through `__errno_location` (`io::Error::last_os_error`).

use core::cell::Cell;
use core::ffi::c_void;

use crate::arch::syscall6;
use crate::errno_text::{self, TextError};
use crate::pthread_key::{Destructor, KeyError, Keys, Values};
use crate::sysno::{AT_FDCWD, SYS_CLOSE, SYS_OPENAT, SYS_READ, SYS_READLINKAT, SYS_WRITE};

unsafe extern "C" {
    /// The address of the auxiliary vector, which the link's `_start`
    /// stores before anything runs.
    static __torajs_auxv: *const u64;
}

/// `AT_NULL`, the type ending the auxiliary vector.
const AT_NULL: u64 = 0;

/// The value of the auxiliary vector entry of type `kind`; 0 when the
/// vector has none.
///
/// # Safety
///
/// `_start` has stored the vector's address.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getauxval(kind: u64) -> u64 {
    let mut p = unsafe { __torajs_auxv };
    loop {
        let (t, v) = unsafe { (*p, *p.add(1)) };
        if t == AT_NULL {
            return 0;
        }
        if t == kind {
            return v;
        }
        p = unsafe { p.add(2) };
    }
}

#[thread_local]
static ERRNO: Cell<i32> = Cell::new(0);

/// The calling thread's `errno`.
#[unsafe(no_mangle)]
pub extern "C" fn __errno_location() -> *mut i32 {
    ERRNO.as_ptr()
}

/// A system call's result as libc returns it: a failure, which the
/// kernel returns as the negated error number, sets `errno` and
/// answers `-1`.
fn status(ret: i64) -> i64 {
    if ret < 0 {
        ERRNO.set(-ret as i32);
        -1
    } else {
        ret
    }
}

/// # Safety
///
/// `path` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn open(path: *const u8, flags: i32, mode: u32) -> i32 {
    let ret = unsafe {
        syscall6(
            SYS_OPENAT,
            i64::from(AT_FDCWD),
            path as i64,
            i64::from(flags),
            i64::from(mode),
            0,
            0,
        )
    };
    status(ret) as i32
}

/// # Safety
///
/// `buf` has room for `n` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn read(fd: i32, buf: *mut u8, n: usize) -> isize {
    let ret = unsafe { syscall6(SYS_READ, i64::from(fd), buf as i64, n as i64, 0, 0, 0) };
    status(ret) as isize
}

/// # Safety
///
/// `fd` is a descriptor the caller owns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn close(fd: i32) -> i32 {
    let ret = unsafe { syscall6(SYS_CLOSE, i64::from(fd), 0, 0, 0, 0, 0) };
    status(ret) as i32
}

/// # Safety
///
/// `buf` holds `n` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn write(fd: i32, buf: *const u8, n: usize) -> isize {
    let ret = unsafe { syscall6(SYS_WRITE, i64::from(fd), buf as i64, n as i64, 0, 0, 0) };
    status(ret) as isize
}

/// # Safety
///
/// `path` is a NUL-terminated string and `buf` has room for `size`
/// bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn readlink(path: *const u8, buf: *mut u8, size: usize) -> isize {
    let ret = unsafe {
        syscall6(
            SYS_READLINKAT,
            i64::from(AT_FDCWD),
            path as i64,
            buf as i64,
            size as i64,
            0,
            0,
        )
    };
    status(ret) as isize
}

/// Ends the process with `code`. Nothing registers an exit handler in
/// a program without a libc, so there is none to run first.
#[unsafe(no_mangle)]
pub extern "C" fn exit(code: i32) -> ! {
    crate::safe::exit(code)
}

/// Ends the process by `SIGABRT`, as the runtime's own abort does.
#[unsafe(no_mangle)]
pub extern "C" fn abort() -> ! {
    crate::extern_api::__torajs_syscall_abort()
}

/// The text of error `errnum` into `buf`, NUL-terminated: 0, or
/// `ERANGE` when cut to fit `len` bytes, or `EINVAL` for a number with
/// no text (written as `Unknown error <n>`).
///
/// # Safety
///
/// `buf` has room for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __xpg_strerror_r(errnum: i32, buf: *mut u8, len: usize) -> i32 {
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, len) };
    errno_text::write_text(errnum, buf).map_or_else(TextError::errno, |()| 0)
}

static KEYS: Keys = Keys::new();

#[thread_local]
static VALUES: Values = Values::new();

/// # Safety
///
/// `key` has room for a key number.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_key_create(key: *mut u32, destructor: Option<Destructor>) -> i32 {
    match KEYS.create(destructor) {
        Ok(k) => {
            unsafe { key.write(k) };
            0
        }
        Err(e) => e.errno(),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pthread_key_delete(key: u32) -> i32 {
    KEYS.delete(key).map_or_else(KeyError::errno, |()| 0)
}

#[unsafe(no_mangle)]
pub extern "C" fn pthread_setspecific(key: u32, value: *const c_void) -> i32 {
    VALUES
        .set(&KEYS, key, value.cast_mut())
        .map_or_else(KeyError::errno, |()| 0)
}

#[unsafe(no_mangle)]
pub extern "C" fn pthread_getspecific(key: u32) -> *mut c_void {
    VALUES.get(&KEYS, key)
}

/// Runs the calling thread's key destructors, and through std's key the
/// drops of its `thread_local!` variables. A thread calls this as it
/// exits, after its last Rust code. The process's exit does not: a
/// torajs program leaves through the exit system call on every target,
/// running no thread's thread-local drops.
///
/// # Safety
///
/// The calling thread runs no code after this that touches its
/// thread-local variables.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_thread_exit_dtors() {
    unsafe { VALUES.run_destructors(&KEYS) }
}
