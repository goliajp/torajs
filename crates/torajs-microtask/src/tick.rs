//! The `process.nextTick` queue, a second [`Ring`]. Node runs it to
//! empty each time it turns to the microtasks, and again whenever they
//! run dry (`processTicksAndRejections`): a tick goes ahead of every
//! microtask pending when it was queued, and a tick queued by a
//! microtask waits for the microtasks queued with it.
//!
//! The first tick installs the host loop, the one place that runs the
//! ticks: a program that queues none pays nothing for them.

use super::ring::{Job, Ring};
use super::{MicrotaskFn, clear_kept_objects, host};

pub(crate) static TICKS: Ring = Ring::new();

/// Queue `(fn, arg)` on the tick queue.
///
/// # Safety
/// `fn_` must be a valid C function pointer with the
/// `extern "C" fn(arg: i64)` signature.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_tick_enqueue(fn_: MicrotaskFn, arg: i64) {
    TICKS.push(Job { fn_, arg }, host::install_loop);
}

/// Run the ticks to empty, the ones they queue included; each ends at
/// a job boundary.
///
/// # Safety
/// No job is running.
pub(crate) unsafe fn run_ticks() {
    if TICKS.is_empty() {
        return;
    }
    loop {
        let t = unsafe { TICKS.pop() };
        unsafe { (t.fn_)(t.arg) };
        unsafe { clear_kept_objects() };
        if TICKS.is_empty() {
            break;
        }
    }
    TICKS.reset();
}
