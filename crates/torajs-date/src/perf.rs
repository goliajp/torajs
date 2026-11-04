//! `performance.now()` / `performance.timeOrigin` (W3C High Resolution
//! Time §4–§5): milliseconds since the time origin on a monotonic
//! clock, and the origin itself as a wall-clock time.
//!
//! The origin is the process's start, which the kernel keeps
//! (`kern.proc.pid` → `p_starttime`). The first call reads it once,
//! together with the wall clock and the monotonic counter at that
//! moment; every later reading is that offset plus the counter's
//! advance, so readings never go backwards when the wall clock is set.

use core::sync::atomic::{AtomicU64, Ordering};

/// `sysctl(int *name, u_int namelen, void *old, size_t *oldlenp,
/// void *new, size_t newlen)` (`<sys/syscall.h>` `SYS_sysctl`).
#[cfg(target_os = "macos")]
const SYS_SYSCTL: u32 = 202;
/// `getpid(void)`.
#[cfg(target_os = "macos")]
const SYS_GETPID: u32 = 20;
/// `{CTL_KERN, KERN_PROC, KERN_PROC_PID}` (`<sys/sysctl.h>`).
#[cfg(target_os = "macos")]
const MIB_KERN_PROC_PID: [i32; 3] = [1, 14, 1];
/// `sizeof(struct kinfo_proc)` on 64-bit Darwin; `kp_proc.p_starttime`
/// (a `struct timeval`) opens it.
#[cfg(target_os = "macos")]
const KINFO_PROC_SIZE: usize = 648;

/// Counter ticks at the first reading; 0 until then.
static BASE_TICKS: AtomicU64 = AtomicU64::new(0);
/// `performance.now()` at `BASE_TICKS`, as f64 bits.
static BASE_MS: AtomicU64 = AtomicU64::new(0);
/// `performance.timeOrigin`, as f64 bits.
static ORIGIN_MS: AtomicU64 = AtomicU64::new(0);

/// The generic timer's virtual count (`CNTVCT_EL0`): monotonic, and
/// never set back with the wall clock.
#[cfg(target_arch = "aarch64")]
fn ticks() -> u64 {
    let t: u64;
    unsafe { core::arch::asm!("mrs {}, cntvct_el0", out(reg) t, options(nomem, nostack)) };
    t
}

#[cfg(target_arch = "aarch64")]
fn tick_hz() -> u64 {
    let f: u64;
    unsafe { core::arch::asm!("mrs {}, cntfrq_el0", out(reg) f, options(nomem, nostack)) };
    f
}

/// Nanoseconds on `CLOCK_MONOTONIC`. The TSC's rate is not exposed to
/// user space and need not be constant, and the runtime does not look
/// up vDSO symbols, so the clock is read through the syscall.
#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
fn ticks() -> u64 {
    let mut ts = [0i64; 2];
    unsafe {
        torajs_syscall::syscall3(
            torajs_syscall::sysno::SYS_CLOCK_GETTIME,
            torajs_syscall::sysno::CLOCK_MONOTONIC as i64,
            ts.as_mut_ptr() as i64,
            0,
        )
    };
    ts[0] as u64 * 1_000_000_000 + ts[1] as u64
}

#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
fn tick_hz() -> u64 {
    1_000_000_000
}

fn wall_ms() -> f64 {
    match torajs_syscall::gettimeofday() {
        Ok((sec, usec)) => sec as f64 * 1000.0 + usec as f64 / 1000.0,
        Err(_) => 0.0,
    }
}

/// The process's start as wall-clock milliseconds, `None` when the
/// kernel does not answer.
#[cfg(target_os = "macos")]
fn process_start_ms() -> Option<f64> {
    let pid = unsafe { torajs_syscall::syscall0(SYS_GETPID) };
    if pid <= 0 {
        return None;
    }
    let mib = [
        MIB_KERN_PROC_PID[0],
        MIB_KERN_PROC_PID[1],
        MIB_KERN_PROC_PID[2],
        pid as i32,
    ];
    let mut info = [0u8; KINFO_PROC_SIZE];
    let mut len: usize = KINFO_PROC_SIZE;
    let raw = unsafe {
        torajs_syscall::syscall6(
            SYS_SYSCTL,
            mib.as_ptr() as i64,
            mib.len() as i64,
            info.as_mut_ptr() as i64,
            &mut len as *mut usize as i64,
            0,
            0,
        )
    };
    if raw < 0 || len < 16 {
        return None;
    }
    let sec = i64::from_ne_bytes(info[0..8].try_into().ok()?);
    let usec = i32::from_ne_bytes(info[8..12].try_into().ok()?);
    (sec > 0).then(|| sec as f64 * 1000.0 + usec as f64 / 1000.0)
}

/// The process's start as wall-clock milliseconds, `None` when the
/// kernel does not answer. Linux keeps the start in `/proc/self/stat`
/// (field 22, `USER_HZ` ticks since boot on the boot-time clock); the
/// wall clock minus the boot-time clock is the boot's wall-clock time.
#[cfg(target_os = "linux")]
fn process_start_ms() -> Option<f64> {
    use torajs_syscall::sysno::{CLOCK_BOOTTIME, CLOCK_REALTIME, O_RDONLY, USER_HZ};
    let fd = unsafe { torajs_syscall::open(c"/proc/self/stat".as_ptr().cast(), O_RDONLY) }.ok()?;
    let mut buf = [0u8; 1024];
    let n = unsafe { torajs_syscall::read(fd, &mut buf) };
    let _ = torajs_syscall::close(fd);
    let stat = &buf[..n.ok()?];
    // field 2, the command name, may itself hold spaces and parens; the
    // fields after the last `)` are numbers, the first of them field 3
    let rest = &stat[stat.iter().rposition(|&b| b == b')')? + 2..];
    let field = rest.split(|&b| b == b' ').nth(22 - 3)?;
    let mut ticks = 0u64;
    for &d in field {
        if !d.is_ascii_digit() {
            return None;
        }
        ticks = ticks.checked_mul(10)?.checked_add(u64::from(d - b'0'))?;
    }
    // no process starts at the boot instant: a zero start is the kernel
    // not answering, as qemu-user's synthesized /proc/self/stat does
    if ticks == 0 {
        return None;
    }
    let boot_ms = clock_ms(CLOCK_REALTIME)? - clock_ms(CLOCK_BOOTTIME)?;
    Some(boot_ms + ticks as f64 * 1000.0 / USER_HZ as f64)
}

#[cfg(target_os = "linux")]
fn clock_ms(clock: i32) -> Option<f64> {
    let mut ts = [0i64; 2];
    let raw = unsafe {
        torajs_syscall::syscall3(
            torajs_syscall::sysno::SYS_CLOCK_GETTIME,
            clock as i64,
            ts.as_mut_ptr() as i64,
            0,
        )
    };
    (raw == 0).then(|| ts[0] as f64 * 1000.0 + ts[1] as f64 / 1_000_000.0)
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
