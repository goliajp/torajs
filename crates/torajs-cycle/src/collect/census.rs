//! Collector counters, present only under `--cfg torajs_census`: how
//! often it ran, how many roots it walked, and how long in counter
//! ticks (`cntvct_el0`, frequency reported alongside; on x86-64 the
//! TSC, whose rate user space cannot read, so no frequency line).

use core::sync::atomic::{AtomicU64, Ordering};

static COLLECTS: AtomicU64 = AtomicU64::new(0);
static ROOTS: AtomicU64 = AtomicU64::new(0);
static PARKED_CELLS: AtomicU64 = AtomicU64::new(0);
static PARKED_ENVS: AtomicU64 = AtomicU64::new(0);
static TICKS: AtomicU64 = AtomicU64::new(0);
static MAX_TICKS: AtomicU64 = AtomicU64::new(0);

/// Swept corpses by heap tag (tags past the table share its last slot),
/// the most one collect swept, and closures by code address.
const TAGS: usize = 256;
static CORPSE_TAGS: [AtomicU64; TAGS] = [const { AtomicU64::new(0) }; TAGS];
static MAX_CORPSES: AtomicU64 = AtomicU64::new(0);
const FNS: usize = 128;
static CORPSE_FN_ADDRS: [AtomicU64; FNS] = [const { AtomicU64::new(0) }; FNS];
static CORPSE_FN_COUNTS: [AtomicU64; FNS] = [const { AtomicU64::new(0) }; FNS];
static CORPSE_FN_LOST: AtomicU64 = AtomicU64::new(0);

unsafe extern "C" {
    fn __torajs_census_emit(name: *const u8, len: usize, value: u64);
}

#[cfg(target_arch = "aarch64")]
pub fn now() -> u64 {
    let t: u64;
    unsafe { core::arch::asm!("mrs {}, cntvct_el0", out(reg) t, options(nomem, nostack)) };
    t
}

#[cfg(target_arch = "x86_64")]
pub fn now() -> u64 {
    let (lo, hi): (u32, u32);
    unsafe { core::arch::asm!("rdtsc", out("eax") lo, out("edx") hi, options(nomem, nostack)) };
    (u64::from(hi) << 32) | u64::from(lo)
}

#[cfg(target_arch = "aarch64")]
fn freq() -> u64 {
    let f: u64;
    unsafe { core::arch::asm!("mrs {}, cntfrq_el0", out(reg) f, options(nomem, nostack)) };
    f
}

/// A cell the root walk freed because it died while buffered.
pub fn parked(env: bool) {
    PARKED_CELLS.fetch_add(1, Ordering::Relaxed);
    if env {
        PARKED_ENVS.fetch_add(1, Ordering::Relaxed);
    }
}

/// A corpse the collect swept: its tag and, for a closure, its code
/// address (0 otherwise).
pub fn corpse(tag: u16, fn_addr: u64) {
    CORPSE_TAGS[usize::from(tag).min(TAGS - 1)].fetch_add(1, Ordering::Relaxed);
    if fn_addr == 0 {
        return;
    }
    for (addr, count) in CORPSE_FN_ADDRS.iter().zip(&CORPSE_FN_COUNTS) {
        let a = addr.load(Ordering::Relaxed);
        if a == 0 {
            addr.store(fn_addr, Ordering::Relaxed);
        } else if a != fn_addr {
            continue;
        }
        count.fetch_add(1, Ordering::Relaxed);
        return;
    }
    CORPSE_FN_LOST.fetch_add(1, Ordering::Relaxed);
}

/// The corpses one collect swept.
pub fn corpses_in_collect(n: u64) {
    MAX_CORPSES.fetch_max(n, Ordering::Relaxed);
}

pub fn record(roots: u64, start: u64) {
    let dt = now().wrapping_sub(start);
    COLLECTS.fetch_add(1, Ordering::Relaxed);
    ROOTS.fetch_add(roots, Ordering::Relaxed);
    TICKS.fetch_add(dt, Ordering::Relaxed);
    MAX_TICKS.fetch_max(dt, Ordering::Relaxed);
}

fn emit(name: &[u8], v: u64) {
    unsafe { __torajs_census_emit(name.as_ptr(), name.len(), v) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_cycle_census_dump() {
    emit(b"cycle.collects", COLLECTS.load(Ordering::Relaxed));
    emit(b"cycle.roots", ROOTS.load(Ordering::Relaxed));
    emit(b"cycle.parked_cells", PARKED_CELLS.load(Ordering::Relaxed));
    emit(b"cycle.parked_envs", PARKED_ENVS.load(Ordering::Relaxed));
    emit(b"cycle.ticks", TICKS.load(Ordering::Relaxed));
    emit(b"cycle.max_ticks", MAX_TICKS.load(Ordering::Relaxed));
    #[cfg(target_arch = "aarch64")]
    emit(b"cycle.tick_hz", freq());
    emit(b"cycle.max_corpses", MAX_CORPSES.load(Ordering::Relaxed));
    for (tag, c) in CORPSE_TAGS.iter().enumerate() {
        let v = c.load(Ordering::Relaxed);
        if v != 0 {
            let mut name = [0u8; 32];
            let at = named(&mut name, b"cycle.corpse_tag.", tag as u64, 10);
            emit(&name[..at], v);
        }
    }
    for (addr, count) in CORPSE_FN_ADDRS.iter().zip(&CORPSE_FN_COUNTS) {
        let a = addr.load(Ordering::Relaxed);
        if a != 0 {
            let mut name = [0u8; 48];
            let at = named(&mut name, b"cycle.corpse_fn.0x", a, 16);
            emit(&name[..at], count.load(Ordering::Relaxed));
        }
    }
    emit(
        b"cycle.corpse_fn_lost",
        CORPSE_FN_LOST.load(Ordering::Relaxed),
    );
}

/// `prefix` then `v` in `radix` into `buf`; answers the length.
fn named(buf: &mut [u8], prefix: &[u8], mut v: u64, radix: u64) -> usize {
    buf[..prefix.len()].copy_from_slice(prefix);
    let mut digits = [0u8; 20];
    let mut n = 0;
    loop {
        digits[n] = b"0123456789abcdef"[(v % radix) as usize];
        n += 1;
        v /= radix;
        if v == 0 {
            break;
        }
    }
    let mut at = prefix.len();
    for d in digits[..n].iter().rev() {
        buf[at] = *d;
        at += 1;
    }
    at
}
