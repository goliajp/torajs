//! aarch64 Linux syscall trampoline.
//!
//! ABI (`syscall(2)`, "Architecture calling conventions"):
//! - syscall number in `x8`
//! - args in `x0..x5`
//! - trap instruction `svc #0`
//! - result in `x0`; a value in `[-4095, -1]` is `-errno`, which is
//!   already the convention [`crate::safe`] decodes, so no flag test
//!   follows the trap
//!
//! The kernel keeps every register but `x0` across the trap; the
//! clobber list still names the AAPCS64 caller-saved set, the same
//! contract as the Darwin trampoline, so no caller's register
//! allocation depends on which kernel the archive was built for.

use core::arch::asm;

/// 6-argument raw syscall. Returns `x0` verbatim — negative values are
/// `-errno`.
///
/// # Safety
///
/// Caller passes a valid number and arguments of the types the kernel
/// expects for it.
#[inline]
pub unsafe fn syscall6(sysno: u32, a0: i64, a1: i64, a2: i64, a3: i64, a4: i64, a5: i64) -> i64 {
    #[cfg(torajs_census)]
    crate::census::tick(sysno);
    unsafe { syscall6_raw(sysno, a0, a1, a2, a3, a4, a5) }
}

/// The trampoline itself, uncounted: what the census dump writes
/// through so it does not count its own lines.
///
/// # Safety
///
/// As [`syscall6`].
#[inline]
pub unsafe fn syscall6_raw(
    sysno: u32,
    a0: i64,
    a1: i64,
    a2: i64,
    a3: i64,
    a4: i64,
    a5: i64,
) -> i64 {
    let ret: i64;
    unsafe {
        asm!(
            "svc #0",
            in("x8") sysno as i64,
            inlateout("x0") a0 => ret,
            in("x1") a1,
            in("x2") a2,
            in("x3") a3,
            in("x4") a4,
            in("x5") a5,
            clobber_abi("C"),
            options(nostack),
        );
    }
    ret
}

/// 3-argument raw syscall.
///
/// # Safety
///
/// Same contract as [`syscall6`].
#[inline]
pub unsafe fn syscall3(sysno: u32, a0: i64, a1: i64, a2: i64) -> i64 {
    unsafe { syscall6(sysno, a0, a1, a2, 0, 0, 0) }
}

/// 1-argument raw syscall.
///
/// # Safety
///
/// Same contract as [`syscall6`].
#[inline]
pub unsafe fn syscall1(sysno: u32, a0: i64) -> i64 {
    unsafe { syscall6(sysno, a0, 0, 0, 0, 0, 0) }
}

/// 0-argument raw syscall.
///
/// # Safety
///
/// Same contract as [`syscall6`].
#[inline]
pub unsafe fn syscall0(sysno: u32) -> i64 {
    unsafe { syscall6(sysno, 0, 0, 0, 0, 0, 0) }
}
