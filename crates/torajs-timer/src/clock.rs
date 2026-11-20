//! Milliseconds of the monotonic clock, `ticks * 1000 / hz` rounded
//! down, without a 128-bit division per reading.
//!
//! With g = gcd(1000, hz), d = hz / g and k = 1000 / g, the answer is
//! floor(ticks * k / d) = q * k + floor(r * k / d) for q = floor(ticks / d)
//! and r = ticks - q * d. Both divisions are by the invariant d, done as
//! a multiply by c = ceil(2^128 / d): for every n < 2^64,
//! floor(n / d) = floor(c * n / 2^128), since c * d = 2^128 + e with
//! e < d makes the error term e * n / 2^128 smaller than d - r. The
//! result equals the 128-bit quotient for every 64-bit tick count.
//!
//! The constants are worked out on the first reading. Where they do
//! not apply (d < 2, or r * k could pass 2^64) every reading takes the
//! 128-bit quotient instead.

use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

use torajs_syscall::{monotonic_hz, monotonic_ticks};

/// The constants of one tick rate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Consts {
    d: u64,
    k: u64,
    c_hi: u64,
    c_lo: u64,
}

const UNSET: u8 = 0;
const FAST: u8 = 1;
const WIDE: u8 = 2;

/// UNSET until the first reading; FAST once the four constants below
/// are written (released after them), WIDE when they do not apply.
static MODE: AtomicU8 = AtomicU8::new(UNSET);
static D: AtomicU64 = AtomicU64::new(0);
static K: AtomicU64 = AtomicU64::new(0);
static C_HI: AtomicU64 = AtomicU64::new(0);
static C_LO: AtomicU64 = AtomicU64::new(0);

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Consts {
    /// The constants of `hz` ticks a second, or None where they do not
    /// apply.
    pub(crate) fn of(hz: u64) -> Option<Consts> {
        if hz == 0 {
            return None;
        }
        let g = gcd(1000, hz);
        let (d, k) = (hz / g, 1000 / g);
        // r < d <= hz, so r * k < hz * 1000
        if d < 2 || hz.checked_mul(1000).is_none() {
            return None;
        }
        // c = floor((2^128 - 1) / d) + 1, which d >= 2 keeps in range
        let c = u128::MAX / d as u128 + 1;
        Some(Consts {
            d,
            k,
            c_hi: (c >> 64) as u64,
            c_lo: c as u64,
        })
    }

    /// floor(n / d).
    fn quot(&self, n: u64) -> u64 {
        let n = n as u128;
        let t = self.c_hi as u128 * n + ((self.c_lo as u128 * n) >> 64);
        (t >> 64) as u64
    }

    /// floor(ticks * 1000 / hz), truncated to 64 bits as the 128-bit
    /// quotient is.
    pub(crate) fn ms(&self, ticks: u64) -> u64 {
        let q = self.quot(ticks);
        let whole = q.wrapping_mul(self.k);
        if self.k == 1 {
            return whole;
        }
        let r = ticks - q * self.d;
        whole.wrapping_add(self.quot(r * self.k))
    }
}

/// The 128-bit quotient, for a rate the constants do not cover.
pub(crate) fn wide_ms(ticks: u64, hz: u64) -> u64 {
    (ticks as u128 * 1000 / hz as u128) as u64
}

/// Milliseconds of the monotonic clock.
pub(crate) fn now_ms() -> u64 {
    let ticks = monotonic_ticks();
    match MODE.load(Ordering::Acquire) {
        FAST => Consts {
            d: D.load(Ordering::Relaxed),
            k: K.load(Ordering::Relaxed),
            c_hi: C_HI.load(Ordering::Relaxed),
            c_lo: C_LO.load(Ordering::Relaxed),
        }
        .ms(ticks),
        WIDE => wide_ms(ticks, monotonic_hz()),
        _ => first_ms(ticks),
    }
}

#[cold]
fn first_ms(ticks: u64) -> u64 {
    let hz = monotonic_hz();
    match Consts::of(hz) {
        Some(c) => {
            D.store(c.d, Ordering::Relaxed);
            K.store(c.k, Ordering::Relaxed);
            C_HI.store(c.c_hi, Ordering::Relaxed);
            C_LO.store(c.c_lo, Ordering::Relaxed);
            MODE.store(FAST, Ordering::Release);
            c.ms(ticks)
        }
        None => {
            MODE.store(WIDE, Ordering::Release);
            wide_ms(ticks, hz)
        }
    }
}
