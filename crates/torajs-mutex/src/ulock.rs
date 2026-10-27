//! The Darwin park / wake pair: `__ulock_wait(UL_COMPARE_AND_WAIT)` /
//! `__ulock_wake(UL_COMPARE_AND_WAIT)`.

use core::ffi::c_void;
use core::sync::atomic::AtomicU32;

use torajs_syscall::sysno::{SYS_ULOCK_WAIT, SYS_ULOCK_WAKE, UL_COMPARE_AND_WAIT};
use torajs_syscall::{syscall3, syscall6};

/// Park until `*word != value` or a wake arrives; returns at once when
/// the word already differs. Spurious returns happen, so the caller
/// re-checks the word.
#[inline]
pub(crate) fn wait(word: &AtomicU32, value: u32) {
    // timeout 0 waits forever; the result is not needed because the
    // caller re-reads the word either way
    unsafe {
        ulock_wait(
            UL_COMPARE_AND_WAIT,
            word as *const AtomicU32 as *const c_void,
            value as u64,
            0,
        );
    }
}

/// Wake one thread parked on `word`.
#[inline]
pub(crate) fn wake_one(word: &AtomicU32) {
    unsafe {
        ulock_wake(
            UL_COMPARE_AND_WAIT,
            word as *const AtomicU32 as *const c_void,
            0,
        );
    }
}

/// Raw `__ulock_wait` syscall. Park the current thread until
/// `*(u32 *)addr != value` or `timeout_us` elapses (0 = forever).
/// Returns the syscall's `x0` return verbatim (≥ 0 success, < 0
/// = -errno).
///
/// # Safety
///
/// `addr` must point to a valid `AtomicU32` aligned to 4 bytes.
/// The atomic value at `addr` must remain valid for the duration
/// of the park.
#[inline]
unsafe fn ulock_wait(operation: u32, addr: *const c_void, value: u64, timeout_us: u32) -> i64 {
    // __ulock_wait(uint32_t op, void *addr, uint64_t value, uint32_t timeout_us)
    // 4-arg syscall — use the 6-arg trampoline with explicit zeros
    // for the unused tail so `timeout_us` lands in x3 and not x2.
    unsafe {
        syscall6(
            SYS_ULOCK_WAIT,
            operation as i64,
            addr as i64,
            value as i64,
            timeout_us as i64,
            0,
            0,
        )
    }
}

/// Raw `__ulock_wake` syscall. Wake threads parked on the same
/// addr. Returns wake count (≥ 0 success, < 0 = -errno).
///
/// # Safety
///
/// `addr` is the same as the one passed to `ulock_wait`.
#[inline]
unsafe fn ulock_wake(operation: u32, addr: *const c_void, wake_value: u64) -> i64 {
    // __ulock_wake(uint32_t op, void *addr, uint64_t wake_value)
    unsafe {
        syscall3(
            SYS_ULOCK_WAKE,
            operation as i64,
            addr as i64,
            wake_value as i64,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Direct ulock_wait probe — calls the syscall with a quick
    /// timeout (1 ms) on an address whose value MATCHES `value`,
    /// so kernel parks us briefly then returns -ETIMEDOUT.
    /// Verifies the syscall itself is reachable and doesn't
    /// SIGSEGV the caller, and the timeout arg lands correctly.
    #[test]
    fn ulock_wait_with_brief_timeout_does_not_crash() {
        let state = AtomicU32::new(7);
        // state value is 7, we wait while *addr == 7 → kernel parks.
        // Timeout 1000 us = 1 ms; no one wakes us → kernel returns
        // -ETIMEDOUT or similar negative errno.
        let rc = unsafe {
            ulock_wait(
                UL_COMPARE_AND_WAIT,
                &state as *const AtomicU32 as *const c_void,
                7,     // matching value
                1_000, // 1 ms timeout
            )
        };
        // Either rc < 0 (timeout / interrupted) or rc >= 0 (state
        // changed via spurious wake) — both fine. The point is we
        // returned at all without SIGSEGV.
        let _ = rc;
    }
}
