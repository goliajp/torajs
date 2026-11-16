//! The process's one completion queue: the sources that wait on
//! descriptors register with it, and the loop turns it.
//!
//! It shares the process-wide ownership of the source slots: one queue
//! a process, made by the first source that asks for it. Only that
//! call fills [`__torajs_loop_io_turn`], and the loop reaches the queue
//! through that pointer only, so a program whose sources never ask (a
//! timer alone) links none of the queue or its kernel calls.

use core::ffi::c_void;
use core::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};

use torajs_ioq::Ioq;

/// Null until the first [`__torajs_loop_io`], then the leaked queue.
static IO: AtomicPtr<Ioq> = AtomicPtr::new(ptr::null_mut());

/// Null until the first [`__torajs_loop_io`], then [`io_turn`].
/// Exported so that the optimizer cannot see `io_turn` as its only
/// non-null value: knowing it, it calls the queue directly from the
/// loop, and every program with a timer links the kernel calls.
#[unsafe(no_mangle)]
pub static __torajs_loop_io_turn: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

/// The type [`__torajs_loop_io_turn`] holds when it is not null.
pub type IoTurn = unsafe extern "C" fn(timeout_ms: i32) -> i64;

/// Turn the queue once, waiting at most `timeout_ms` milliseconds
/// (negative: no limit): the number of completions run, or `-errno`
/// when the kernel refused the wait.
///
/// # Safety
/// The queue exists (only [`__torajs_loop_io`] stores this function)
/// and no completion callback is running.
unsafe extern "C" fn io_turn(timeout_ms: i32) -> i64 {
    match unsafe { Ioq::turn(IO.load(Ordering::Relaxed), timeout_ms) } {
        Ok(n) => n as i64,
        Err(e) => -i64::from(e.0),
    }
}

/// The process's completion queue, made on the first call. The
/// runtime is single-threaded: a caller keeps no reference across a
/// turn, and registers with it only between turns.
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_loop_io() -> *mut Ioq {
    let mut q = IO.load(Ordering::Relaxed);
    if q.is_null() {
        q = Box::into_raw(Box::new(Ioq::new()));
        IO.store(q, Ordering::Relaxed);
        let turn: IoTurn = io_turn;
        __torajs_loop_io_turn.store(turn as *mut c_void, Ordering::Relaxed);
    }
    q
}
