//! kqueue: one registration per descriptor, and one call that both
//! submits registration changes and waits for events. Constants and the
//! `struct kevent` layout are the SDK's `<sys/event.h>`.
//!
//! Nothing here keeps state between calls; the change and event tables
//! are the caller's.

use core::ffi::c_void;

use crate::Errno;
use crate::arch::{syscall0, syscall3, syscall6};
use crate::safe::decode;
use crate::sysno::{SYS_FCNTL, SYS_KEVENT, SYS_KQUEUE};

pub const EVFILT_READ: i16 = -1;
pub const EVFILT_WRITE: i16 = -2;

pub const EV_ADD: u16 = 0x0001;
pub const EV_DELETE: u16 = 0x0002;
pub const EV_ONESHOT: u16 = 0x0010;
pub const EV_CLEAR: u16 = 0x0020;
/// Answer every change with an `EV_ERROR` entry (`data` 0 on success)
/// and return no pending events in the same call.
pub const EV_RECEIPT: u16 = 0x0040;
pub const EV_ERROR: u16 = 0x4000;
pub const EV_EOF: u16 = 0x8000;

const EINTR: i64 = 4;
const F_SETFD: i64 = 2;
const FD_CLOEXEC: i64 = 1;

/// `struct kevent`, 32 bytes on a 64-bit userland.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kevent {
    pub ident: usize,
    pub filter: i16,
    pub flags: u16,
    pub fflags: u32,
    pub data: isize,
    pub udata: *mut c_void,
}

const _: () = assert!(size_of::<Kevent>() == 32);

impl Kevent {
    /// A change entry: `flags` applied to filter `filter` of `fd`.
    #[inline]
    pub const fn change(fd: i32, filter: i16, flags: u16, udata: *mut c_void) -> Kevent {
        Kevent {
            ident: fd as usize,
            filter,
            flags,
            fflags: 0,
            data: 0,
            udata,
        }
    }

    /// An all-zero entry, for sizing event tables.
    pub const ZERO: Kevent = Kevent::change(0, 0, 0, core::ptr::null_mut());
}

#[repr(C)]
struct Timespec {
    sec: i64,
    nsec: i64,
}

/// A new kqueue, closed on exec.
#[inline]
pub fn kqueue() -> Result<i32, Errno> {
    let kq = decode(unsafe { syscall0(SYS_KQUEUE) })? as i32;
    if let Err(e) = decode(unsafe { syscall3(SYS_FCNTL, kq as i64, F_SETFD, FD_CLOEXEC) }) {
        let _ = crate::close(kq);
        return Err(e);
    }
    Ok(kq)
}

/// Submit `changes` to `kq`, then wait at most `timeout_ms`
/// milliseconds (negative: no limit) for events; the number of entries
/// written to `events`. A failed change comes back as an event with
/// `EV_ERROR` and the errno in `data` when `events` has room for it.
///
/// An interrupted wait with a limit answers 0, like
/// [`crate::spawn::poll_for`]; one without a limit is resumed. Either
/// way the changes count as submitted: the kernel applies them before
/// it sleeps.
#[inline]
pub fn kevent(
    kq: i32,
    changes: &[Kevent],
    events: &mut [Kevent],
    timeout_ms: i32,
) -> Result<usize, Errno> {
    let ts = Timespec {
        sec: (timeout_ms.max(0) / 1000) as i64,
        nsec: (timeout_ms.max(0) % 1000) as i64 * 1_000_000,
    };
    let ts_ptr = if timeout_ms < 0 {
        0
    } else {
        &ts as *const Timespec as i64
    };
    let mut changes = changes;
    loop {
        let raw = unsafe {
            syscall6(
                SYS_KEVENT,
                kq as i64,
                changes.as_ptr() as i64,
                changes.len() as i64,
                events.as_mut_ptr() as i64,
                events.len() as i64,
                ts_ptr,
            )
        };
        if raw != -EINTR {
            return decode(raw).map(|n| n as usize);
        }
        if timeout_ms >= 0 {
            return Ok(0);
        }
        changes = &[];
    }
}

#[cfg(test)]
mod tests;
