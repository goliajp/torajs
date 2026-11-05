//! `performance.now()` / `performance.timeOrigin` (W3C High Resolution
//! Time §4–§5): milliseconds since the time origin on a monotonic
//! clock, and the origin itself as a wall-clock time.
//!
//! The origin is the process's start, which the kernel keeps. The
//! first call reads it once, together with the wall clock and the
//! monotonic counter at that moment; every later reading is that offset plus the counter's
//! advance, so readings never go backwards when the wall clock is set.

use core::sync::atomic::{AtomicU64, Ordering};

use torajs_syscall::{monotonic_hz as tick_hz, monotonic_ticks as ticks, process_start_ms};

/// Counter ticks at the first reading; 0 until then.
static BASE_TICKS: AtomicU64 = AtomicU64::new(0);
/// `performance.now()` at `BASE_TICKS`, as f64 bits.
static BASE_MS: AtomicU64 = AtomicU64::new(0);
/// `performance.timeOrigin`, as f64 bits.
static ORIGIN_MS: AtomicU64 = AtomicU64::new(0);

fn wall_ms() -> f64 {
    match torajs_syscall::gettimeofday() {
        Ok((sec, usec)) => sec as f64 * 1000.0 + usec as f64 / 1000.0,
        Err(_) => 0.0,
    }
}

fn base() -> (u64, f64) {
    let t = BASE_TICKS.load(Ordering::Relaxed);
    if t != 0 {
        return (t, f64::from_bits(BASE_MS.load(Ordering::Relaxed)));
    }
    let t = ticks();
    let wall = wall_ms();
    let origin = process_start_ms().filter(|s| *s <= wall).unwrap_or(wall);
    let at = wall - origin;
    ORIGIN_MS.store(origin.to_bits(), Ordering::Relaxed);
    BASE_MS.store(at.to_bits(), Ordering::Relaxed);
    BASE_TICKS.store(t.max(1), Ordering::Relaxed);
    (t.max(1), at)
}

/// `performance.now()`.
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_perf_now() -> f64 {
    let (t0, at) = base();
    let dt = ticks().saturating_sub(t0);
    at + dt as f64 * 1000.0 / tick_hz() as f64
}

/// `performance.timeOrigin`.
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_perf_time_origin() -> f64 {
    base();
    f64::from_bits(ORIGIN_MS.load(Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn now_is_monotonic_and_after_the_origin() {
        let a = __torajs_perf_now();
        let b = __torajs_perf_now();
        assert!(a >= 0.0 && b >= a);
        let origin = __torajs_perf_time_origin();
        let wall = wall_ms();
        assert!((origin + b - wall).abs() < 1000.0, "{origin} {b} {wall}");
    }
}
