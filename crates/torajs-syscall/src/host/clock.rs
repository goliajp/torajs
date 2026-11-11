//! A monotonic clock that is never set back with the wall clock: a
//! counter and its rate. arm64 reads the generic timer; x86_64 has no
//! user-readable rate for the TSC, so it counts nanoseconds of a clock
//! the OS keeps.

/// Counter ticks of a monotonic clock that is never set back with the
/// wall clock; [`monotonic_hz`] of them make a second.
///
/// On arm64 the generic timer's virtual count (`CNTVCT_EL0`).
#[cfg(target_arch = "aarch64")]
#[inline]
pub fn monotonic_ticks() -> u64 {
    let t: u64;
    unsafe { core::arch::asm!("mrs {}, cntvct_el0", out(reg) t, options(nomem, nostack)) };
    t
}

/// Ticks per second of [`monotonic_ticks`].
#[cfg(target_arch = "aarch64")]
#[inline]
pub fn monotonic_hz() -> u64 {
    let f: u64;
    unsafe { core::arch::asm!("mrs {}, cntfrq_el0", out(reg) f, options(nomem, nostack)) };
    f
}

/// Counter ticks of a monotonic clock that is never set back with the
/// wall clock; [`monotonic_hz`] of them make a second.
///
/// Nanoseconds on `CLOCK_MONOTONIC`. The TSC's rate is not exposed to
/// user space and need not be constant, and the runtime does not look
/// up vDSO symbols, so the clock is read through the syscall.
#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
#[inline]
pub fn monotonic_ticks() -> u64 {
    let mut ts = [0i64; 2];
    unsafe {
        crate::arch::syscall3(
            crate::sysno::SYS_CLOCK_GETTIME,
            crate::sysno::CLOCK_MONOTONIC as i64,
            ts.as_mut_ptr() as i64,
            0,
        )
    };
    ts[0] as u64 * 1_000_000_000 + ts[1] as u64
}

/// Ticks per second of [`monotonic_ticks`].
#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
#[inline]
pub fn monotonic_hz() -> u64 {
    1_000_000_000
}

/// Counter ticks of a monotonic clock that is never set back with the
/// wall clock; [`monotonic_hz`] of them make a second.
///
/// Nanoseconds on `CLOCK_UPTIME_RAW`, the clock arm64's counter runs
/// (`mach_absolute_time`). XNU has no clock syscall and the TSC's rate
/// is not given to user space (nor kept under translation), so the
/// clock is read through libSystem, which every Mach-O links.
#[cfg(all(target_arch = "x86_64", target_os = "macos"))]
#[inline]
pub fn monotonic_ticks() -> u64 {
    /// `CLOCK_UPTIME_RAW` in `<time.h>`.
    const CLOCK_UPTIME_RAW: u32 = 8;
    unsafe extern "C" {
        fn clock_gettime_nsec_np(clock: u32) -> u64;
    }
    unsafe { clock_gettime_nsec_np(CLOCK_UPTIME_RAW) }
}

/// Ticks per second of [`monotonic_ticks`].
#[cfg(all(target_arch = "x86_64", target_os = "macos"))]
#[inline]
pub fn monotonic_hz() -> u64 {
    1_000_000_000
}

/// Counter ticks of a monotonic clock that is never set back with the
/// wall clock; [`monotonic_hz`] of them make a second.
///
/// The performance counter, whose rate the system fixes at boot.
#[cfg(all(target_arch = "x86_64", target_os = "windows"))]
#[inline]
pub fn monotonic_ticks() -> u64 {
    let mut t = 0i64;
    unsafe { crate::win32::QueryPerformanceCounter(&mut t) };
    t as u64
}

/// Ticks per second of [`monotonic_ticks`].
#[cfg(all(target_arch = "x86_64", target_os = "windows"))]
#[inline]
pub fn monotonic_hz() -> u64 {
    let mut f = 0i64;
    unsafe { crate::win32::QueryPerformanceFrequency(&mut f) };
    f as u64
}
