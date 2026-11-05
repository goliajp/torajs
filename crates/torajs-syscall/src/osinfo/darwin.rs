//! The Darwin half of [`super`]. Most answers are a `sysctl`: the
//! fixed names by number, the rest translated through the kernel's
//! name-to-MIB entry first. The per-CPU times come from the Mach host
//! interface and the account entry from `getpwuid_r`, both through
//! libSystem, as libuv reads them.

use core::ffi::{CStr, c_char};

use super::{Cpu, Passwd, Uname};
use crate::arch::{syscall0, syscall6};
use crate::sysno::*;

/// `sysctl(mib, old, &len, NULL, 0)`: the length of the value written.
#[inline]
fn sysctl(mib: &[i32], out: &mut [u8]) -> Option<usize> {
    let mut len = out.len();
    let raw = unsafe {
        syscall6(
            SYS_SYSCTL,
            mib.as_ptr() as i64,
            mib.len() as i64,
            out.as_mut_ptr() as i64,
            &mut len as *mut usize as i64,
            0,
            0,
        )
    };
    (raw >= 0).then_some(len)
}

/// The value of the `sysctl` called `name`.
#[inline]
fn sysctl_named(name: &[u8], out: &mut [u8]) -> Option<usize> {
    let mut mib = [0i32; 12];
    let mut len = core::mem::size_of_val(&mib);
    let raw = unsafe {
        syscall6(
            SYS_SYSCTL,
            MIB_NAME2OID.as_ptr() as i64,
            MIB_NAME2OID.len() as i64,
            mib.as_mut_ptr() as i64,
            &mut len as *mut usize as i64,
            name.as_ptr() as i64,
            name.len() as i64,
        )
    };
    if raw < 0 {
        return None;
    }
    sysctl(&mib[..len / 4], out)
}

/// A string value, its NUL dropped.
#[inline]
fn text(len: Option<usize>, buf: &[u8]) -> Option<usize> {
    let len = len?;
    Some(buf[..len].iter().position(|&b| b == 0).unwrap_or(len))
}

/// An integer value of 4 or 8 bytes.
#[inline]
fn int(len: Option<usize>, buf: &[u8; 8]) -> Option<u64> {
    match len? {
        4 => Some(u32::from_ne_bytes(buf[..4].try_into().ok()?) as u64),
        8 => Some(u64::from_ne_bytes(*buf)),
        _ => None,
    }
}

#[inline]
fn int_mib(mib: &[i32]) -> Option<u64> {
    let mut buf = [0u8; 8];
    int(sysctl(mib, &mut buf), &buf)
}

#[inline]
fn int_named(name: &[u8]) -> Option<u64> {
    let mut buf = [0u8; 8];
    int(sysctl_named(name, &mut buf), &buf)
}

#[inline]
pub(super) fn uname(field: Uname, buf: &mut [u8; 256]) -> Option<usize> {
    let mib = match field {
        Uname::Sysname => MIB_KERN_OSTYPE,
        Uname::Release => MIB_KERN_OSRELEASE,
        Uname::Version => MIB_KERN_VERSION,
        Uname::Machine => MIB_HW_MACHINE,
        Uname::Nodename => MIB_KERN_HOSTNAME,
    };
    let len = sysctl(&mib, buf);
    text(len, buf)
}

/// `hw.activecpu`, what `sysconf(_SC_NPROCESSORS_ONLN)` answers.
#[inline]
pub(super) fn available_parallelism() -> Option<u32> {
    int_named(b"hw.activecpu").map(|n| n as u32)
}

/// `hw.cpufrequency` where the host has it; Apple silicon does not,
/// and there the timebase frequency times the clock rate stands in,
/// as libuv computes it.
#[inline]
fn cpu_speed_mhz() -> Option<u64> {
    if let Some(hz) = int_named(b"hw.cpufrequency") {
        return Some(hz / 1_000_000);
    }
    let tb = int_named(b"hw.tbfrequency")?;
    let mut info = [0u8; 20];
    let len = sysctl(&MIB_KERN_CLOCKRATE, &mut info)?;
    let rate = i32::from_ne_bytes(info[..4].try_into().ok()?);
    (len >= 4 && rate > 0).then(|| tb * rate as u64 / 1_000_000)
}

/// `processor_cpu_load_info`: per CPU, the ticks spent in each state.
const PROCESSOR_CPU_LOAD_INFO: i32 = 2;
const CPU_STATE_USER: usize = 0;
const CPU_STATE_SYSTEM: usize = 1;
const CPU_STATE_IDLE: usize = 2;
const CPU_STATE_NICE: usize = 3;
const CPU_STATE_MAX: usize = 4;
const SC_CLK_TCK: i32 = 3;

// these libSystem names are reached only from `#[inline]` functions, so
// they land in the calling crate's object, not in every archive that
// carries this crate
unsafe extern "C" {
    // the function form of `<mach/mach_init.h>`'s `mach_task_self_`
    // variable, so this import is a call like every other one here
    fn mach_task_self() -> u32;
    fn mach_host_self() -> u32;
    fn host_processor_info(
        host: u32,
        flavor: i32,
        processor_count: *mut u32,
        info: *mut *mut u32,
        info_count: *mut u32,
    ) -> i32;
    fn vm_deallocate(task: u32, address: usize, size: usize) -> i32;
    fn mach_port_deallocate(task: u32, name: u32) -> i32;
    fn sysconf(name: i32) -> i64;
    fn getpwuid_r(
        uid: u32,
        pwd: *mut PasswdC,
        buf: *mut c_char,
        buflen: usize,
        result: *mut *mut PasswdC,
    ) -> i32;
}

/// Every CPU reports the package's brand string and clock rate; the
/// ticks of all of them come from one `host_processor_info` call, each
/// times `1000 / CLK_TCK`, as libuv's `uv_cpu_info` reads them.
#[inline]
pub(super) fn cpus(mut visit: impl FnMut(Cpu<'_>)) -> Option<u32> {
    let mut brand = [0u8; 256];
    let model_len = text(
        sysctl_named(b"machdep.cpu.brand_string", &mut brand),
        &brand,
    );
    let model = model_len.map(|n| &brand[..n]);
    let speed_mhz = cpu_speed_mhz();
    let ticks_per_sec = unsafe { sysconf(SC_CLK_TCK) };
    if ticks_per_sec <= 0 {
        return None;
    }
    let ms_per_tick = 1000 / ticks_per_sec as u64;
    let (mut n, mut info, mut count) = (0u32, core::ptr::null_mut::<u32>(), 0u32);
    let (host, task) = unsafe { (mach_host_self(), mach_task_self()) };
    let kr = unsafe {
        host_processor_info(host, PROCESSOR_CPU_LOAD_INFO, &mut n, &mut info, &mut count)
    };
    if kr == 0 {
        // the kernel mapped `count` words into this task, which it frees below
        let load = unsafe { core::slice::from_raw_parts(info, count as usize) };
        for ticks in load.as_chunks::<CPU_STATE_MAX>().0.iter().take(n as usize) {
            let ms = |state: usize| u64::from(ticks[state]) * ms_per_tick;
            visit(Cpu {
                model,
                speed_mhz,
                times_ms: [
                    ms(CPU_STATE_USER),
                    ms(CPU_STATE_NICE),
                    ms(CPU_STATE_SYSTEM),
                    ms(CPU_STATE_IDLE),
                    0,
                ],
            });
        }
        unsafe { vm_deallocate(task, info as usize, count as usize * size_of::<u32>()) };
    }
    unsafe { mach_port_deallocate(task, host) };
    (kr == 0).then_some(n)
}

#[inline]
pub(super) fn total_memory() -> Option<u64> {
    int_mib(&MIB_HW_MEMSIZE)
}

/// Free and speculative pages together, as `host_statistics` counts
/// them.
#[inline]
pub(super) fn free_memory() -> Option<u64> {
    let free = int_named(b"vm.page_free_count")?;
    let speculative = int_named(b"vm.page_speculative_count").unwrap_or(0);
    Some((free + speculative) * int_mib(&MIB_HW_PAGESIZE)?)
}

/// Whole seconds since `kern.boottime`, as libuv counts them.
#[inline]
pub(super) fn uptime_secs() -> Option<f64> {
    let mut tv = [0u8; 16];
    let len = sysctl(&MIB_KERN_BOOTTIME, &mut tv)?;
    let boot = i64::from_ne_bytes(tv[..8].try_into().ok()?);
    let (now, _) = crate::gettimeofday().ok()?;
    (len >= 8).then(|| (now - boot) as f64)
}

/// `struct loadavg`: three fixed-point averages, then their scale.
#[inline]
pub(super) fn loadavg() -> Option<[f64; 3]> {
    let mut la = [0u8; 24];
    let len = sysctl(&MIB_VM_LOADAVG, &mut la)?;
    let scale = i64::from_ne_bytes(la[16..24].try_into().ok()?);
    if len < 24 || scale <= 0 {
        return None;
    }
    let avg = |i: usize| -> Option<f64> {
        let v = u32::from_ne_bytes(la[i * 4..i * 4 + 4].try_into().ok()?);
        Some(v as f64 / scale as f64)
    };
    Some([avg(0)?, avg(1)?, avg(2)?])
}

#[inline]
pub(super) fn effective_ids() -> (u32, u32) {
    let uid = unsafe { syscall0(SYS_GETEUID) };
    let gid = unsafe { syscall0(SYS_GETEGID) };
    (uid as u32, gid as u32)
}

/// `struct passwd` (`<pwd.h>`) as nine words: `pw_name` is the first,
/// `pw_dir` the seventh and `pw_shell` the eighth.
type PasswdC = [usize; 9];
const PW_NAME: usize = 0;
const PW_DIR: usize = 6;
const PW_SHELL: usize = 7;

#[inline]
pub(super) fn passwd(uid: u32, buf: &mut [u8]) -> Option<Passwd<'_>> {
    let mut pw: PasswdC = [0; 9];
    let mut found = core::ptr::null_mut();
    let rc = unsafe { getpwuid_r(uid, &mut pw, buf.as_mut_ptr().cast(), buf.len(), &mut found) };
    if rc != 0 || found.is_null() {
        return None;
    }
    // the strings were written into `buf`, which the entry borrows
    unsafe {
        Some(Passwd {
            name: c_bytes(pw[PW_NAME])?,
            dir: c_bytes(pw[PW_DIR])?,
            shell: c_bytes(pw[PW_SHELL])?,
        })
    }
}

/// The bytes of the C string at `p`, `None` for a null one.
///
/// # Safety
/// `p` is null or a NUL-terminated string that outlives `'a`.
#[inline]
unsafe fn c_bytes<'a>(p: usize) -> Option<&'a [u8]> {
    let p = p as *const c_char;
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_bytes())
}
