//! The global object's side of error reporting (HTML §8.1.4.6 "report
//! an exception", §8.1.4.7 unhandled promise rejections), for a program
//! that has the injected global event target (`reportError`, `onerror`,
//! `onunhandledrejection`, `addEventListener` on the global).
//!
//! - [`__torajs_unhandled_rejection_hook_simple`] /
//!   [`__torajs_unhandled_rejection_hook_closure`] install the injected
//!   function that fires `unhandledrejection` at the global target. The
//!   exit sweep ([`super::unhandled`]) calls it for every rejection still
//!   unhandled there, ahead of a `process.on("unhandledRejection")`
//!   listener and the default report; when the event was canceled the
//!   function calls [`__torajs_unhandled_rejection_handled`], and the
//!   sweep goes no further with that rejection.
//! - [`__torajs_report_error_mark`]: `reportError` printed an error
//!   nobody canceled, so the run ends with 1, as a reported rejection's
//!   does.

use core::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use crate::closure_abi;
use crate::layout::as_promise;
use crate::unhandled::{UNHANDLED_REJECTION_OCCURRED, box_reason_as_anyvalue};

unsafe extern "C" {
    fn __torajs_rc_inc(p: *mut c_void);
}

/// The injected `(reason: any, promise: any) => void` function, as a
/// named function's entry and as the two faces of a closure entry (the
/// closure ABI's env and hidden argc first, with the receiver or not).
type SimpleFn = unsafe extern "C" fn(reason: i64, promise: i64);
type ClosureFn = unsafe extern "C" fn(env: *mut c_void, argc: i64, reason: i64, promise: i64);
type RecvClosureFn =
    unsafe extern "C" fn(env: *mut c_void, argc: i64, recv: i64, reason: i64, promise: i64);

/// The installed function: a named function's entry, or a closure env
/// this slot holds a count on (installed once, held until the exit).
static HOOK: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
/// How the sweep calls [`HOOK`]: [`fire_simple`] or [`fire_closure`],
/// stored by the installer. The sweep reaches the callers only through
/// this slot, so a program that installs no hook links neither.
static FIRE: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static CANCELED: AtomicBool = AtomicBool::new(false);

type Fire = unsafe extern "C" fn(promise: *mut c_void);

/// Install a named function the exit sweep fires `unhandledrejection`
/// through. Its entry lives in `.text`, so nothing is retained.
///
/// # Safety
/// `f` is NULL or the entry of a compiled `fn(reason: any, promise: any)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_unhandled_rejection_hook_simple(f: *mut c_void) {
    HOOK.store(f, Ordering::Relaxed);
    FIRE.store(fire_simple as Fire as *mut c_void, Ordering::Relaxed);
}

/// [`__torajs_unhandled_rejection_hook_simple`] for a closure, whose env
/// is kept alive until the process ends. The injected source installs
/// one function once.
///
/// # Safety
/// `env` is NULL or a live closure env cell of a two-parameter function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_unhandled_rejection_hook_closure(env: *mut c_void) {
    if !env.is_null() {
        unsafe { __torajs_rc_inc(env) };
    }
    HOOK.store(env, Ordering::Relaxed);
    FIRE.store(fire_closure as Fire as *mut c_void, Ordering::Relaxed);
}

/// The boxed reason of the rejected promise `p`, and `p` as a value.
///
/// # Safety
/// `p` is a live promise cell.
unsafe fn args(p: *mut c_void) -> (i64, i64) {
    let pp = as_promise(p);
    let reason = unsafe { box_reason_as_anyvalue((*pp).value, (*pp).value_is_heap) };
    (reason, p as i64)
}

unsafe extern "C" fn fire_simple(p: *mut c_void) {
    let (reason, promise) = unsafe { args(p) };
    let f = HOOK.load(Ordering::Relaxed);
    if !f.is_null() {
        // SAFETY: the simple installer stored a named function's entry.
        unsafe { core::mem::transmute::<*mut c_void, SimpleFn>(f)(reason, promise) };
    }
}

unsafe extern "C" fn fire_closure(p: *mut c_void) {
    let (reason, promise) = unsafe { args(p) };
    let env = HOOK.load(Ordering::Relaxed);
    if env.is_null() {
        return;
    }
    // SAFETY: the closure installer stored a live env it holds a count on.
    unsafe {
        let entry = closure_abi::fn_ptr(env);
        if closure_abi::wants_receiver(env) {
            let recv = closure_abi::undefined_box();
            let f = core::mem::transmute::<*mut c_void, RecvClosureFn>(entry);
            f(env, 2, recv, reason, promise);
        } else {
            core::mem::transmute::<*mut c_void, ClosureFn>(entry)(env, 2, reason, promise);
        }
    }
}

/// The `unhandledrejection` event being fired was canceled.
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_unhandled_rejection_handled() {
    CANCELED.store(true, Ordering::Relaxed);
}

/// An error `reportError` reported: the run ends with 1. A symbol of
/// its own, which the link reads as "something can make the exit code
/// non-zero" alongside the rejection tracker.
#[unsafe(no_mangle)]
#[inline(never)]
pub extern "C" fn __torajs_report_error_mark() {
    UNHANDLED_REJECTION_OCCURRED.store(1, Ordering::Relaxed);
}

/// Fire `unhandledrejection` for the rejected promise `p`; whether a listener or the handler canceled it.
/// `false` when no hook is installed.
///
/// # Safety
/// `p` is a live promise cell, which the caller keeps alive across the
/// call.
pub(crate) unsafe fn dispatch(p: *mut c_void) -> bool {
    let fire = FIRE.load(Ordering::Relaxed);
    if fire.is_null() {
        return false;
    }
    CANCELED.store(false, Ordering::Relaxed);
    // SAFETY: only the two installers store here, each one of the callers.
    unsafe { core::mem::transmute::<*mut c_void, Fire>(fire)(p) };
    CANCELED.load(Ordering::Relaxed)
}
