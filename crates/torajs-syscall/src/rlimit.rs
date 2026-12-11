//! Resource limits: reading the stack limit, raising the open-descriptor limit.

use crate::safe::{Errno, decode};
#[cfg(target_os = "macos")]
use crate::sysno::SYS_GETRLIMIT;
#[cfg(target_os = "macos")]
use crate::sysno::SYS_SETRLIMIT;

/// `RLIMIT_STACK` in `<sys/resource.h>`.
const RLIMIT_STACK: i64 = 3;

/// `RLIMIT_NOFILE` in `<sys/resource.h>`.
#[cfg(target_os = "macos")]
const RLIMIT_NOFILE: i64 = 8;
#[cfg(target_os = "linux")]
const RLIMIT_NOFILE: i64 = 7;

/// Where the soft limit stops when the hard limit is higher.
const NOFILE_CEILING: u64 = 1 << 20;

/// `struct rlimit`.
#[repr(C)]
struct Rlimit {
    cur: u64,
    max: u64,
}

/// The soft stack limit in bytes: the size the kernel gives the main
/// thread's stack at exec.
#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
pub fn stack_limit() -> Result<u64, Errno> {
    let mut r = Rlimit { cur: 0, max: 0 };
    let raw: i64;
    // The trap clobbers what a call may (x0-x17, NZCV, the
    // caller-saved vector registers) and keeps v8-v15 as a call does.
    // `clobber_abi("C")` would name v8-v15 whole, which costs the caller
    // a save of d8-d15 for nothing: this one call sits on the release
    // path that every artifact links.
    unsafe {
        core::arch::asm!(
            "svc #0x80",
            "b.cc 1f",
            "neg x0, x0",
            "1:",
            inlateout("x16") SYS_GETRLIMIT as i64 => _,
            inlateout("x0") RLIMIT_STACK => raw,
            inlateout("x1") &mut r as *mut Rlimit as i64 => _,
            lateout("x2") _, lateout("x3") _, lateout("x4") _, lateout("x5") _,
            lateout("x6") _, lateout("x7") _, lateout("x8") _, lateout("x9") _,
            lateout("x10") _, lateout("x11") _, lateout("x12") _, lateout("x13") _,
            lateout("x14") _, lateout("x15") _, lateout("x17") _,
            lateout("v0") _, lateout("v1") _, lateout("v2") _, lateout("v3") _,
            lateout("v4") _, lateout("v5") _, lateout("v6") _, lateout("v7") _,
            lateout("v16") _, lateout("v17") _, lateout("v18") _, lateout("v19") _,
            lateout("v20") _, lateout("v21") _, lateout("v22") _, lateout("v23") _,
            lateout("v24") _, lateout("v25") _, lateout("v26") _, lateout("v27") _,
            lateout("v28") _, lateout("v29") _, lateout("v30") _, lateout("v31") _,
            options(nostack),
        );
    }
    decode(raw).map(|_| r.cur)
}

/// The soft stack limit in bytes: the size the kernel gives the main
/// thread's stack at exec. The x86_64 trampoline already names only
/// what the trap clobbers.
#[cfg(all(target_arch = "x86_64", target_os = "macos"))]
pub fn stack_limit() -> Result<u64, Errno> {
    let mut r = Rlimit { cur: 0, max: 0 };
    let raw = unsafe {
        crate::arch::syscall3(SYS_GETRLIMIT, RLIMIT_STACK, &mut r as *mut Rlimit as i64, 0)
    };
    decode(raw).map(|_| r.cur)
}

/// The soft stack limit in bytes, through `prlimit64(0, RLIMIT_STACK,
/// NULL, &old)`: aarch64 Linux has no `getrlimit` of its own.
#[cfg(target_os = "linux")]
pub fn stack_limit() -> Result<u64, Errno> {
    let mut r = Rlimit { cur: 0, max: 0 };
    let raw = unsafe {
        crate::arch::syscall6(
            crate::sysno::SYS_PRLIMIT64,
            0,
            RLIMIT_STACK,
            0,
            &mut r as *mut Rlimit as i64,
            0,
            0,
        )
    };
    decode(raw).map(|_| r.cur)
}

/// Raise the soft open-descriptor limit to the hard limit, at most
/// 2^20. A soft limit already at least that high is left alone, and so
/// is the limit when the kernel refuses the change. Keeps no state: a
/// repeated call costs one more read.
#[cfg(target_os = "macos")]
pub fn raise_nofile() {
    let mut r = Rlimit { cur: 0, max: 0 };
    let get = &mut r as *mut Rlimit as i64;
    if decode(unsafe { crate::arch::syscall3(SYS_GETRLIMIT, RLIMIT_NOFILE, get, 0) }).is_err() {
        return;
    }
    let want = r.max.min(NOFILE_CEILING);
    if r.cur >= want {
        return;
    }
    let new = Rlimit {
        cur: want,
        max: r.max,
    };
    let set = &new as *const Rlimit as i64;
    let _ = decode(unsafe { crate::arch::syscall3(SYS_SETRLIMIT, RLIMIT_NOFILE, set, 0) });
}

/// Raise the soft open-descriptor limit to the hard limit, at most
/// 2^20, reading and writing through `prlimit64`. A soft limit already
/// at least that high is left alone, and so is the limit when the
/// kernel refuses the change. Keeps no state: a repeated call costs one
/// more read.
#[cfg(target_os = "linux")]
pub fn raise_nofile() {
    use crate::sysno::SYS_PRLIMIT64;
    let mut r = Rlimit { cur: 0, max: 0 };
    let get = &mut r as *mut Rlimit as i64;
    if decode(unsafe { crate::arch::syscall6(SYS_PRLIMIT64, 0, RLIMIT_NOFILE, 0, get, 0, 0) })
        .is_err()
    {
        return;
    }
    let want = r.max.min(NOFILE_CEILING);
    if r.cur >= want {
        return;
    }
    let new = Rlimit {
        cur: want,
        max: r.max,
    };
    let set = &new as *const Rlimit as i64;
    let _ = decode(unsafe { crate::arch::syscall6(SYS_PRLIMIT64, 0, RLIMIT_NOFILE, set, 0, 0, 0) });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agrees_with_libc() {
        unsafe extern "C" {
            fn getrlimit(resource: i32, rlp: *mut Rlimit) -> i32;
        }
        let mut r = Rlimit { cur: 0, max: 0 };
        assert_eq!(unsafe { getrlimit(RLIMIT_STACK as i32, &mut r) }, 0);
        assert_eq!(stack_limit(), Ok(r.cur));
        assert!(r.cur <= r.max);
    }

    #[test]
    fn raises_the_soft_descriptor_limit() {
        unsafe extern "C" {
            fn getrlimit(resource: i32, rlp: *mut Rlimit) -> i32;
            fn setrlimit(resource: i32, rlp: *const Rlimit) -> i32;
        }
        let mut r = Rlimit { cur: 0, max: 0 };
        assert_eq!(unsafe { getrlimit(RLIMIT_NOFILE as i32, &mut r) }, 0);
        let max = r.max;
        r.cur = 200.min(max);
        assert_eq!(unsafe { setrlimit(RLIMIT_NOFILE as i32, &r) }, 0);
        raise_nofile();
        assert_eq!(unsafe { getrlimit(RLIMIT_NOFILE as i32, &mut r) }, 0);
        assert_eq!((r.cur, r.max), (max.min(1 << 20), max));
        raise_nofile();
        let mut again = Rlimit { cur: 0, max: 0 };
        assert_eq!(unsafe { getrlimit(RLIMIT_NOFILE as i32, &mut again) }, 0);
        assert_eq!((again.cur, again.max), (r.cur, r.max));
    }
}
