//! The timers of `setTimeout` / `setInterval` / `clearTimeout` /
//! `clearInterval`, as node and bun run them (the HTML timer
//! initialization steps, with node's delay coercion), and the
//! immediates of `setImmediate` / `clearImmediate` ([`immediate`]).
//!
//! A timer is a heap cell ([`cell`]); the armed ones sit in a min-heap
//! by expiry and arming order ([`heap`]); [`source`] runs them as the
//! timer source of the host loop (torajs-microtask `host`), one due
//! timer per step with the microtasks drained between, and tells the
//! loop how long it may wait for the next one. Delays are whole
//! milliseconds of the monotonic clock.
//!
//! The archive is its own: only a program that sets a timer links it.

mod arg_error;
mod cell;
mod clock;
mod heap;
mod ids;
mod immediate;
mod methods;
mod source;
mod tick;
mod values;

use core::ffi::c_void;

use torajs_abi::nanbox::VALUE_UNDEFINED;
use torajs_abi::{HeapHeader, Tag};

use crate::arg_error::{Setter, raise_not_callable};
use crate::cell::{ARMED, CLEARED, DONE, Kind, REFRESHED, RUNNING, Timeout};

unsafe extern "C" {
    #[link_name = "__torajs_libc_malloc"]
    fn malloc(size: usize) -> *mut c_void;
    fn __torajs_anyv_rc_inc(v: u64);
    fn __torajs_anyv_rc_dec(v: u64);
    fn __torajs_anyv_to_number(v: u64) -> f64;
    fn __torajs_throw_check() -> i64;
    /// torajs-anyvalue — §7.2.3 IsCallable, taking the box's stake:
    /// the callable's cell, or the undefined sentinel (stake dropped)
    fn __torajs_anyv_to_callable_cell(v: u64) -> *mut u8;
}

/// The longest delay node and bun keep (`TIMEOUT_MAX`, 2^31 - 1).
const DELAY_MAX: f64 = 2_147_483_647.0;

/// node's `after *= 1; if (!(after >= 1 && after <= TIMEOUT_MAX))
/// after = 1`, in whole milliseconds.
fn delay_ms(d: f64) -> u64 {
    if (1.0..=DELAY_MAX).contains(&d) {
        d as u64
    } else {
        1
    }
}

/// The callback in `v`, owned, or None when it is not callable.
///
/// # Safety
/// `v` is a live AnyValue.
pub(crate) unsafe fn take_callable(v: u64) -> Option<u64> {
    unsafe {
        __torajs_anyv_rc_inc(v);
        let p = __torajs_anyv_to_callable_cell(v);
        let tag = (*(p as *const HeapHeader)).type_tag;
        (tag != Tag::Undefined as u16).then_some(p as u64)
    }
}

/// `setTimeout(cb, delay, ...args)` (`repeat` 0) and `setInterval`
/// (`repeat` 1) over their argument list: the Timeout cell, boxed and
/// owned by the caller; undefined with a TypeError pending when `cb` is
/// not callable.
///
/// # Safety
/// `argv` holds `argc` live AnyValues, which stay the caller's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_timer_set(argv: *const u64, argc: i64, repeat: i64) -> u64 {
    let arg = |i: i64| {
        if i < argc {
            unsafe { argv.add(i as usize).read() }
        } else {
            VALUE_UNDEFINED
        }
    };
    let Some(callback) = (unsafe { take_callable(arg(0)) }) else {
        let setter = if repeat != 0 {
            Setter::Interval
        } else {
            Setter::Timeout
        };
        unsafe { raise_not_callable(setter, argc) };
        return VALUE_UNDEFINED;
    };
    let delay = unsafe { __torajs_anyv_to_number(arg(1)) };
    // a delay whose ToNumber threw (a Symbol, a throwing valueOf) arms
    // nothing
    if unsafe { __torajs_throw_check() } != 0 {
        unsafe { __torajs_anyv_rc_dec(callback) };
        return VALUE_UNDEFINED;
    }
    let delay = delay_ms(delay);
    let (args, n) = unsafe { own_args(argv, argc, 2) };
    let kind = if repeat != 0 {
        Kind::Interval
    } else {
        Kind::Timeout
    };
    unsafe {
        let t = cell::alloc(callback, args, n, delay, kind);
        source::install();
        source::arm(t, source::now_ms() + delay);
        ids::on_live(t);
        // the caller's reference, beside the heap's
        (*t).header.refcount += 1;
        t as u64
    }
}

/// The arguments from index `from` on (after the delay, or after an
/// immediate's callback), each value retained, as a cell's `args`
/// holds them: a lone one in place, more in a block.
///
/// # Safety
/// As [`__torajs_timer_set`].
pub(crate) unsafe fn own_args(argv: *const u64, argc: i64, from: i64) -> (u64, u32) {
    if argc <= from {
        return (0, 0);
    }
    let n = (argc - from) as usize;
    unsafe {
        if n == 1 {
            let v = argv.add(from as usize).read();
            __torajs_anyv_rc_inc(v);
            return (v, 1);
        }
        let args = malloc(n * 8) as *mut u64;
        for i in 0..n {
            let v = argv.add(from as usize + i).read();
            __torajs_anyv_rc_inc(v);
            args.add(i).write(v);
        }
        (args as u64, n as u32)
    }
}

/// `clearTimeout(v)` / `clearInterval(v)` over their argument list (the
/// two share one list of timers): disarm the timer `v` is, or the one
/// whose number it is (`+timer`, or that number's decimal spelling, as
/// bun takes it). Anything else is ignored, an immediate included, as
/// is a timer that already fired.
///
/// # Safety
/// `argv` holds `argc` live AnyValues, which stay the caller's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_timer_clear(argv: *const u64, argc: i64) {
    if argc < 1 {
        return;
    }
    let v = unsafe { argv.read() };
    let t = match cell::from_any(v) {
        Some(t) => Some(t),
        None => unsafe { ids::id_of(v) }.and_then(|id| ids::find(id, source::running())),
    };
    if let Some(t) = t
        && !unsafe { (*t).immediate() }
    {
        unsafe { clear(t) };
    }
}

/// Disarm `t`: out of the heap now, or once its running callback
/// returns.
///
/// # Safety
/// `t` is a live cell.
pub(crate) unsafe fn clear(t: *mut Timeout) {
    unsafe {
        match (*t).state {
            ARMED => {
                source::disarm(t);
                source::release(t, DONE);
            }
            RUNNING | REFRESHED => (*t).state = CLEARED,
            _ => {}
        }
    }
}

extern crate torajs_mmalloc as _;

#[cfg(test)]
mod tests;
