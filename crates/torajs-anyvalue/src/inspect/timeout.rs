//! A timer (`Tag::Timeout`, torajs-timer's cell) in the any lane: its
//! number, which `+timer` and `${timer}` answer (bun's
//! `Timeout.prototype[Symbol.toPrimitive]`); the way console.log
//! prints it, `Timeout (#N)`, `Timeout (#N, repeats)` or
//! `Immediate (#N)`; and the hook
//! its methods are reached through.
//!
//! The methods live in torajs-timer, which stores their arm in
//! [`__torajs_timeout_arm`] when the program sets its first timer: a
//! symbol reference from the dispatcher would link the timers into
//! every program that calls a method on an `any`.
//!
//! It sits under `inspect` for the print, the one of its three uses
//! that has a home of its own here.

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, Ordering};

use torajs_abi::timeout::{FLAG_IMMEDIATE, FLAG_REPEAT, FLAGS_OFF, ID_OFF};

use crate::nanbox::AnyValue;

/// The method arm of a timer receiver (the dispatcher's seam-arm
/// shape), stored by torajs-timer; null until a timer exists.
#[unsafe(no_mangle)]
pub static __torajs_timeout_arm: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

/// The arm [`__torajs_timeout_arm`] holds, or None before any timer was
/// set.
pub(crate) fn method_arm() -> Option<crate::method_call_cell::SeamArm> {
    let p = __torajs_timeout_arm.load(Ordering::Relaxed);
    // SAFETY: torajs-timer stores a function of the seam-arm shape
    (!p.is_null()).then(|| unsafe {
        core::mem::transmute::<*mut c_void, crate::method_call_cell::SeamArm>(p)
    })
}

/// The timer's number.
///
/// # Safety
/// `cell` is a live Timeout cell.
unsafe fn id(cell: *const c_void) -> u32 {
    unsafe { (cell.cast::<u8>().add(ID_OFF) as *const u32).read() }
}

/// `ToPrimitive(timer)` for any hint: its number, boxed.
///
/// # Safety
/// `cell` is a live Timeout cell.
// the unit-test build stubs out the coercion that calls it
#[cfg_attr(test, allow(dead_code))]
pub(crate) unsafe fn to_primitive(cell: *const c_void) -> AnyValue {
    let n = unsafe { id(cell) };
    crate::nanbox::box_i64(i64::from(n))
}

/// `Timeout (#N)`, `Timeout (#N, repeats)` for an interval, or
/// `Immediate (#N)`, no newline.
///
/// # Safety
/// `cell` is a live Timeout cell.
pub(crate) unsafe fn put_inline(cell: *const c_void) {
    use crate::inspect::formatters::{put_bytes, put_i64_inline};
    unsafe {
        let flags = (cell.cast::<u8>().add(FLAGS_OFF) as *const u16).read();
        put_bytes(if flags & FLAG_IMMEDIATE != 0 {
            b"Immediate (#"
        } else {
            b"Timeout (#"
        });
        put_i64_inline(i64::from(id(cell)));
        put_bytes(if flags & FLAG_REPEAT != 0 {
            b", repeats)"
        } else {
            b")"
        });
    }
}
