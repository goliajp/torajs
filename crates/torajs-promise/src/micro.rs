//! `queueMicrotask(cb)` global — closure + named-fn variants, and the
//! same two for `process.nextTick(cb)`, which queue on the tick queue
//! instead (its arguments are the callback's captures by then).
//!
//! Port of `runtime_promise.c` P10.1-A1 section (P6.1, 2026-05-24).
//! ssa_lower picks the right variant based on cb's static type:
//!
//! - `Type::Closure` → `queue_microtask_closure(env)` — env block
//!   carries fn_addr at +8 + captures at +24. Dispatcher loads
//!   fn_addr, calls cb(env), drops env via universal heap-header
//!   dispatch (the env layout's drop_fn at +16 handles per-closure
//!   captures cleanup).
//! - `Type::FnSig` → `queue_microtask_simple(fn_ptr)` — raw fn
//!   pointer, no env. Dispatcher casts back + calls.
//!
//! Both helpers carry the cb/env through the microtask queue's i64
//! `arg` slot — no wrapper struct, just a single-field pack.
//!
//! A callback that throws is an uncaught exception (HTML §8.1.7.3
//! "report an exception", node's `uncaughtException`): no promise
//! catches it, so the dispatcher reports it and the process ends with
//! 1 before any later job runs. Leaving it pending instead would let
//! the next job's throw check take it as that job's own.

use core::ffi::c_void;
use core::sync::atomic::{AtomicI64, Ordering};

use crate::layout::MicrotaskFn;

unsafe extern "C" {
    fn __torajs_rc_inc(p: *mut c_void);
    fn __torajs_value_drop_heap(p: *mut c_void);
    fn __torajs_microtask_enqueue(fn_: MicrotaskFn, arg: i64);
    /// torajs-microtask — the `process.nextTick` queue
    fn __torajs_tick_enqueue(fn_: MicrotaskFn, arg: i64);
    /// torajs-throw — the in-flight flag, read in place as user code
    /// reads it
    static __torajs_throw_active: AtomicI64;
    /// torajs-throw — report the pending throw, exit 1
    fn __torajs_uncaught_exit() -> !;
}

/// The callback a job just called left a throw pending: report it as
/// uncaught and end the process.
#[inline(always)]
unsafe fn exit_on_throw() {
    unsafe {
        if __torajs_throw_active.load(Ordering::Relaxed) != 0 {
            __torajs_uncaught_exit()
        }
    }
}

/// Closure dispatcher. Reads fn_addr from env+8, calls cb(env),
/// then drops the env ref so captures + env block release exactly
/// once after the task fires.
unsafe extern "C" fn queue_micro_closure_dispatch(arg: i64) {
    let env = arg as *mut c_void;
    unsafe {
        let fn_ptr = crate::closure_abi::fn_ptr(env);
        // S1 (RFC 20260810-indirect-argc-abi) — env-first entry takes
        // the hidden argc after the env; queueMicrotask passes none,
        // and hands no receiver either.
        if crate::closure_abi::wants_receiver(env) {
            let cb: unsafe extern "C" fn(*mut c_void, i64, i64) = core::mem::transmute(fn_ptr);
            cb(env, 0, crate::closure_abi::undefined_box());
        } else {
            let cb: unsafe extern "C" fn(*mut c_void, i64) = core::mem::transmute(fn_ptr);
            cb(env, 0);
        }
        exit_on_throw();
        __torajs_value_drop_heap(env);
    }
}

/// `queueMicrotask(closureCb)`. Callers pass the env block; we inc
/// to keep it alive across the microtask delay; the dispatcher
/// pairs that with `value_drop_heap`.
///
/// # Safety
/// `env` is NULL or a live closure env cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_queue_microtask_closure(env: *mut c_void) {
    if env.is_null() {
        return;
    }
    unsafe {
        __torajs_rc_inc(env);
        __torajs_microtask_enqueue(queue_micro_closure_dispatch, env as i64);
    }
}

/// Simple-fn dispatcher — raw fn ptr, no env, no return.
unsafe extern "C" fn queue_micro_simple_dispatch(arg: i64) {
    let cb: unsafe extern "C" fn() = unsafe { core::mem::transmute(arg as *const c_void) };
    unsafe {
        cb();
        exit_on_throw();
    }
}

/// `queueMicrotask(namedFn)`. Fn pointers aren't heap objects so no
/// rc bookkeeping is needed — the code object lives in the binary's
/// .text segment for the lifetime of the program.
///
/// # Safety
/// `fn_ptr` is NULL or the entry of a compiled zero-argument callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_queue_microtask_simple(fn_ptr: *mut c_void) {
    if fn_ptr.is_null() {
        return;
    }
    unsafe { __torajs_microtask_enqueue(queue_micro_simple_dispatch, fn_ptr as i64) };
}

/// `process.nextTick(closureCb)`: [`__torajs_queue_microtask_closure`]
/// on the tick queue.
///
/// # Safety
/// `env` is a live closure env cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_next_tick_closure(env: *mut c_void) {
    unsafe {
        __torajs_rc_inc(env);
        __torajs_tick_enqueue(queue_micro_closure_dispatch, env as i64);
    }
}

/// `process.nextTick(namedFn)`: [`__torajs_queue_microtask_simple`] on
/// the tick queue.
///
/// # Safety
/// `fn_ptr` is the entry of a compiled zero-argument callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_next_tick_simple(fn_ptr: *mut c_void) {
    unsafe { __torajs_tick_enqueue(queue_micro_simple_dispatch, fn_ptr as i64) };
}
