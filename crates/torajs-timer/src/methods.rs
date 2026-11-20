//! The methods of a timer — `ref`, `unref`, `hasRef`, `refresh`,
//! `close` — as the any lane calls them: torajs-anyvalue's method
//! dispatch routes a `Tag::Timeout` receiver to the arm installed in
//! `__torajs_timeout_arm` here, the first time a timer is set. The
//! hook is a pointer rather than a symbol so that a program that sets
//! no timer links none of this crate through the dispatcher.

use core::ffi::{c_char, c_void};
use std::sync::atomic::{AtomicPtr, Ordering};

use torajs_abi::nanbox::{VALUE_UNDEFINED, box_bool};
use torajs_abi::timeout::FLAG_REFED;

use crate::cell::{ARMED, FIRED, REFRESHED, RUNNING, Timeout};
use crate::source;

unsafe extern "C" {
    /// torajs-anyvalue — the method arm of a `Tag::Timeout` receiver
    static __torajs_timeout_arm: AtomicPtr<c_void>;
    fn __torajs_anyv_rc_inc(v: u64);
    fn __torajs_throw_type_error(msg: *const c_char);
}

/// torajs-anyvalue's no-such-method sentinel (`ANY_METHOD_NO_SUCH`):
/// the receiver has no method of that name.
const NO_SUCH: u64 = u64::MAX - 1;

/// The any-lane method dispatcher's arm shape.
type Arm = unsafe extern "C" fn(u64, i64, *const u8, *mut u64, *const u64, i64) -> u64;

pub(crate) fn install() {
    let arm: Arm = timeout_arm;
    unsafe { __torajs_timeout_arm.store(arm as *mut c_void, Ordering::Relaxed) };
}

/// Whether [`install`] ran.
pub(crate) fn installed() -> bool {
    !unsafe { __torajs_timeout_arm.load(Ordering::Relaxed) }.is_null()
}

/// A method named by its WTF-8 spelling.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Method {
    Ref,
    Unref,
    HasRef,
    Refresh,
    Close,
}

impl Method {
    pub(crate) fn of(name: &[u8]) -> Option<Method> {
        Some(match name {
            b"ref" => Method::Ref,
            b"unref" => Method::Unref,
            b"hasRef" => Method::HasRef,
            b"refresh" => Method::Refresh,
            b"close" => Method::Close,
            _ => return None,
        })
    }
}

/// `recv.<name_str>(...)` on a timer: the answer, owned by the caller,
/// or the no-such-method sentinel.
///
/// # Safety
/// `recv` boxes a live Timeout cell; `name_str` is NULL or a live Str
/// cell.
unsafe extern "C" fn timeout_arm(
    recv: u64,
    _mid: i64,
    name_str: *const u8,
    _recv_slot: *mut u64,
    _argv: *const u64,
    _argc: i64,
) -> u64 {
    if name_str.is_null() {
        return NO_SUCH;
    }
    let name = unsafe { torajs_rc::str_wtf8::StrWtf8::of(name_str.cast()) };
    let Some(m) = Method::of(name.as_bytes()) else {
        return NO_SUCH;
    };
    let t = recv as *mut Timeout;
    // an immediate has no `refresh` and no `close` (bun's Immediate)
    if unsafe { (*t).immediate() } && matches!(m, Method::Refresh | Method::Close) {
        return NO_SUCH;
    }
    match m {
        Method::HasRef => return box_bool(unsafe { has_ref(t) }),
        Method::Ref => unsafe { set_ref(t, true) },
        Method::Unref => unsafe { set_ref(t, false) },
        Method::Close => unsafe { crate::clear(t) },
        Method::Refresh => {
            if !unsafe { refresh(t) } {
                unsafe {
                    __torajs_throw_type_error(
                        c"refreshing a timer that already fired is not supported yet".as_ptr(),
                    )
                };
                return VALUE_UNDEFINED;
            }
        }
    }
    // the four answer the timer itself
    unsafe { __torajs_anyv_rc_inc(recv) };
    recv
}

/// Whether `t` holds the process open: referenced, and armed or
/// running.
///
/// # Safety
/// `t` is a live cell.
unsafe fn has_ref(t: *mut Timeout) -> bool {
    unsafe {
        // an immediate stops holding the process open once it is taken
        // off the queue to run
        (*t).refed()
            && match (*t).state {
                ARMED => true,
                RUNNING | REFRESHED => !(*t).immediate(),
                _ => false,
            }
    }
}

/// `ref()` / `unref()`: whether an armed `t` holds the process open.
///
/// # Safety
/// `t` is a live cell.
unsafe fn set_ref(t: *mut Timeout, on: bool) {
    unsafe {
        if (*t).refed() == on {
            return;
        }
        (*t).flags ^= FLAG_REFED;
        if (*t).state == ARMED {
            source::recount(on);
        }
    }
}

/// `refresh()`: re-arm `t` a whole delay from now. A cleared timer
/// stays cleared; false for one that fired, whose callback is gone.
///
/// # Safety
/// `t` is a live cell.
unsafe fn refresh(t: *mut Timeout) -> bool {
    unsafe {
        match (*t).state {
            ARMED => {
                source::disarm(t);
                source::arm(t, source::now_ms() + (*t).delay);
            }
            RUNNING | REFRESHED => {
                (*t).when = source::now_ms() + (*t).delay;
                (*t).state = REFRESHED;
            }
            FIRED => return false,
            _ => {}
        }
        true
    }
}
