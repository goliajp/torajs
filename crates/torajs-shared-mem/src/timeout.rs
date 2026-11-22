//! The `Atomics.wait` timeout, and splitting a finite wait into kernel
//! waits whose timeout fits the kernel's 32-bit microsecond argument.

/// How long a waiter may sleep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timeout {
    Infinite,
    Micros(u64),
}

/// The timeout for a wait of `t` milliseconds: NaN and +Infinity wait
/// forever; -Infinity, negative values and zeros do not wait; any
/// other value is rounded up to whole microseconds, saturating.
pub fn from_ms(t: f64) -> Timeout {
    if t.is_nan() || t == f64::INFINITY {
        return Timeout::Infinite;
    }
    if t <= 0.0 {
        return Timeout::Micros(0);
    }
    let us = t * 1000.0;
    // 2^64: every larger product saturates
    if us >= 18_446_744_073_709_551_616.0 {
        return Timeout::Micros(u64::MAX);
    }
    // `us` is below 2^64, so the cast truncates without saturating and
    // the increment cannot overflow
    let floor = us as u64;
    let ceil = if (floor as f64) < us {
        floor + 1
    } else {
        floor
    };
    Timeout::Micros(ceil)
}

/// The timeout of the next kernel wait for `remaining` microseconds.
/// A kernel timeout of 0 means "forever", so a positive remainder never
/// maps to 0; callers pass 0 only to wait forever.
#[inline]
pub fn next_chunk_us(remaining: u64) -> u32 {
    chunk_with_cap(remaining, u32::MAX)
}

/// [`next_chunk_us`] with a smaller cap than the kernel's, so a test
/// can make a short wait take several chunks.
#[inline]
pub(crate) fn chunk_with_cap(remaining: u64, cap: u32) -> u32 {
    if remaining < cap as u64 {
        remaining as u32
    } else {
        cap
    }
}

/// Microseconds from `now_ticks` to `deadline_ticks` on a clock of
/// `hz` ticks per second, rounded up; 0 once the deadline has passed.
#[inline]
pub fn remaining_us(deadline_ticks: u64, now_ticks: u64, hz: u64) -> u64 {
    if now_ticks >= deadline_ticks {
        return 0;
    }
    let ticks = (deadline_ticks - now_ticks) as u128;
    let us = (ticks * 1_000_000).div_ceil(hz as u128);
    if us > u64::MAX as u128 {
        u64::MAX
    } else {
        us as u64
    }
}

/// The tick at which a wait of `micros` started at `now_ticks` ends,
/// rounded up and saturating.
#[inline]
pub fn deadline_ticks(now_ticks: u64, micros: u64, hz: u64) -> u64 {
    let ticks = (micros as u128 * hz as u128).div_ceil(1_000_000);
    let end = now_ticks as u128 + ticks;
    if end > u64::MAX as u128 {
        u64::MAX
    } else {
        end as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn milliseconds_to_timeout() {
        assert_eq!(from_ms(f64::NAN), Timeout::Infinite);
        assert_eq!(from_ms(f64::INFINITY), Timeout::Infinite);
        assert_eq!(from_ms(f64::NEG_INFINITY), Timeout::Micros(0));
        assert_eq!(from_ms(-1.0), Timeout::Micros(0));
        assert_eq!(from_ms(-0.0), Timeout::Micros(0));
        assert_eq!(from_ms(0.0), Timeout::Micros(0));
        assert_eq!(from_ms(0.0004), Timeout::Micros(1));
        assert_eq!(from_ms(1.0), Timeout::Micros(1000));
        assert_eq!(from_ms(1e300), Timeout::Micros(u64::MAX));
    }

    #[test]
    fn chunks_fit_the_kernel_argument() {
        assert_eq!(next_chunk_us(0), 0);
        assert_eq!(next_chunk_us(1), 1);
        assert_eq!(next_chunk_us(u32::MAX as u64), u32::MAX);
        assert_eq!(next_chunk_us(u32::MAX as u64 + 1), u32::MAX);
        assert_eq!(next_chunk_us(u64::MAX), u32::MAX);
        assert_eq!(chunk_with_cap(5_000, 1_000), 1_000);
        assert_eq!(chunk_with_cap(999, 1_000), 999);
    }

    #[test]
    fn remaining_time_rounds_up() {
        let hz = 1_000_000;
        assert_eq!(remaining_us(1_500, 1_000, hz), 500);
        assert_eq!(remaining_us(1_000, 1_000, hz), 0);
        assert_eq!(remaining_us(1_000, 1_500, hz), 0);
        // 24 MHz: one tick is 1/24 microsecond, so one tick left is 1 us
        let hz = 24_000_000;
        assert_eq!(remaining_us(1_001, 1_000, hz), 1);
        assert_eq!(remaining_us(1_000 + 25, 1_000, hz), 2);
        assert_eq!(remaining_us(1_000 + 24, 1_000, hz), 1);
        // a clock that is not a multiple of a megahertz
        let hz = 32_768;
        assert_eq!(remaining_us(1, 0, hz), 31);
    }

    #[test]
    fn deadlines_round_up_and_saturate() {
        assert_eq!(deadline_ticks(100, 1, 24_000_000), 124);
        assert_eq!(deadline_ticks(100, 1, 32_768), 101);
        assert_eq!(deadline_ticks(100, 0, 24_000_000), 100);
        assert_eq!(deadline_ticks(u64::MAX - 1, 1_000, 24_000_000), u64::MAX);
        assert_eq!(deadline_ticks(0, u64::MAX, 24_000_000), u64::MAX);
    }
}
