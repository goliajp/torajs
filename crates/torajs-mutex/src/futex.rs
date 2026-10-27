//! The Linux park / wake pair: `futex(FUTEX_WAIT_PRIVATE)` /
//! `futex(FUTEX_WAKE_PRIVATE)`, the same compare-and-wait contract as
//! Darwin's `__ulock_wait(UL_COMPARE_AND_WAIT)`.

use core::sync::atomic::AtomicU32;

use torajs_syscall::syscall6;
use torajs_syscall::sysno::{FUTEX_PRIVATE_FLAG, FUTEX_WAIT, FUTEX_WAKE, SYS_FUTEX};

/// Park until `*word != value` or a wake arrives; returns at once when
/// the word already differs. Spurious returns happen, so the caller
/// re-checks the word.
#[inline]
pub(crate) fn wait(word: &AtomicU32, value: u32) {
    // a null timeout waits forever; the result is not needed because
    // the caller re-reads the word either way
    unsafe {
        syscall6(
            SYS_FUTEX,
            word.as_ptr() as i64,
            (FUTEX_WAIT | FUTEX_PRIVATE_FLAG) as i64,
            value as i64,
            0,
            0,
            0,
        )
    };
}

/// Wake one thread parked on `word`.
#[inline]
pub(crate) fn wake_one(word: &AtomicU32) {
    unsafe {
        syscall6(
            SYS_FUTEX,
            word.as_ptr() as i64,
            (FUTEX_WAKE | FUTEX_PRIVATE_FLAG) as i64,
            1,
            0,
            0,
            0,
        )
    };
}
