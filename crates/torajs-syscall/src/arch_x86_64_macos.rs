//! x86_64 macOS syscall trampoline.
//!
//! ABI (XNU `osfmk/mach/i386/syscall_sw.h`, `bsd/dev/i386/systemcalls.c`):
//! - BSD syscall number in `rax`, tagged with the BSD class:
//!   `0x2000000 | number`. The tag is the one difference from the number
//!   arm64 puts in `x16`, so both read [`crate::sysno`]
//! - args in `rdi`, `rsi`, `rdx`, `r10`, `r8`, `r9` (`r10`, not `rcx`:
//!   the `syscall` instruction overwrites `rcx`)
//! - trap instruction `syscall`
//! - result in `rax`, a second result word in `rdx`. **An error sets the
//!   carry flag and leaves the positive `errno` in `rax`**, as on arm64
//!   and unlike Linux, so a positive `rax` alone does not tell a result
//!   from an errno
//!
//! The trampoline negates `rax` when the carry is set, so [`crate::safe`]
//! decodes the same `-errno` convention on every target. The instruction
//! saves the return address in `rcx` and `rflags` in `r11`, and the
//! kernel writes the second result into `rdx`; every other register,
//! vector registers included, comes back as it was.

use core::arch::asm;

/// The BSD class of an x86_64 syscall number (`SYSCALL_CLASS_UNIX`).
const SYSCALL_CLASS_UNIX: i64 = 2 << 24;

/// 6-argument raw syscall. Returns `rax`, negated when the kernel
/// reports an error, so negative values are `-errno`.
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
            "syscall",
            // carry clear is success: skip the negation
            "jnc 2f",
            "neg rax",
            "2:",
            inlateout("rax") SYSCALL_CLASS_UNIX | sysno as i64 => ret,
            in("rdi") a0,
            in("rsi") a1,
            inlateout("rdx") a2 => _,
            in("r10") a3,
            in("r8") a4,
            in("r9") a5,
            lateout("rcx") _,
            lateout("r11") _,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysno::{STDOUT_FD, SYS_GETPID, SYS_WRITE};

    /// All six argument registers reach the kernel in order: `mmap`
    /// reads `r10` (flags) and `r8` (fd), refusing a file-less mapping
    /// whose flags lack `MAP_ANON`, and `r9` (offset): XNU maps a file
    /// at an offset off the page boundary and returns the address of
    /// that byte.
    #[test]
    fn six_args_reach_the_kernel_in_order() {
        use crate::sysno::{MAP_ANON, MAP_PRIVATE, PROT_READ, SYS_MMAP, SYS_MUNMAP};
        let flags = (MAP_PRIVATE | MAP_ANON) as i64;
        let p = unsafe { syscall6(SYS_MMAP, 0, 4096, PROT_READ as i64, flags, -1, 0) };
        assert!(p > 0, "mmap returned {p}");
        assert_eq!(unsafe { syscall3(SYS_MUNMAP, p, 4096, 0) }, 0);
        // fd -1 without MAP_ANON: EBADF, so r10 was read as the flags
        let e = unsafe {
            syscall6(
                SYS_MMAP,
                0,
                4096,
                PROT_READ as i64,
                MAP_PRIVATE as i64,
                -1,
                0,
            )
        };
        assert_eq!(e, -9, "mmap without MAP_ANON returned {e}");
        // offset 1 into this test binary: the byte after the first
        use std::os::fd::AsRawFd;
        let exe = std::env::current_exe().expect("current_exe");
        let want = std::fs::read(&exe).expect("read exe")[1];
        let f = std::fs::File::open(&exe).expect("open exe");
        let fd = f.as_raw_fd() as i64;
        let p = unsafe {
            syscall6(
                SYS_MMAP,
                0,
                4096,
                PROT_READ as i64,
                MAP_PRIVATE as i64,
                fd,
                1,
            )
        };
        assert!(p > 0, "mmap at offset 1 returned {p}");
        assert_eq!(p & 0xfff, 1, "mmap at offset 1 returned {p:#x}");
        assert_eq!(unsafe { *(p as *const u8) }, want);
        assert_eq!(unsafe { syscall3(SYS_MUNMAP, p - 1, 4096, 0) }, 0);
    }

    /// The carry flag, not the sign of `rax`, marks an error: a write to
    /// a descriptor that is not open comes back as `-EBADF`.
    #[test]
    fn an_error_comes_back_negated() {
        let e = unsafe { syscall3(SYS_WRITE, -1, b"x".as_ptr() as i64, 1) };
        assert_eq!(e, -9, "write to fd -1 returned {e}");
    }

    #[test]
    fn raw_write_to_stdout_returns_byte_count() {
        const MSG: &str = "x86_64 macos raw syscall write\n";
        let n = unsafe {
            syscall3(
                SYS_WRITE,
                STDOUT_FD as i64,
                MSG.as_ptr() as i64,
                MSG.len() as i64,
            )
        };
        assert_eq!(n, MSG.len() as i64);
    }

    /// The registers the trap does not clobber survive it: a value held
    /// across many calls comes back unchanged.
    #[test]
    fn values_live_across_the_trap_survive() {
        let mut acc = [0i64; 8];
        for (i, slot) in acc.iter_mut().enumerate() {
            *slot = unsafe { syscall0(SYS_GETPID) } + i as i64;
        }
        let pid = unsafe { syscall0(SYS_GETPID) };
        for (i, v) in acc.iter().enumerate() {
            assert_eq!(*v, pid + i as i64);
        }
    }
}
