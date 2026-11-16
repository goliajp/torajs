//! Allocation sites, present only under `--cfg torajs_census`: every
//! allocation records the return addresses of the frame-pointer chain
//! above the allocator, and the exit dump prints one line per distinct
//! chain with how many allocations took it:
//!
//! ```text
//! census-site-anchor <address of `record`>
//! census-site <count> <return address> <return address> ...
//! census-site-lost <allocations whose chain found no free slot>
//! ```
//!
//! The anchor turns the slid addresses back into the image's own (its
//! address in the symbol table minus the printed one is the slide).
//! The table is static and fixed-size: the allocator cannot allocate
//! to record itself. A chain that finds no free slot within `PROBE`
//! steps counts as lost, so a full table does not slow every new chain.
//!
//! The walk trusts the frame pointer: it holds on Apple targets, whose
//! ABI keeps one, and on builds with `-C force-frame-pointers=yes`.

use core::sync::atomic::{AtomicU64, Ordering};

/// Return addresses kept per chain, the allocator's own frames included.
pub const DEPTH: usize = 10;
const SLOTS: usize = 1 << 13;
const PROBE: usize = 64;

const ZERO: AtomicU64 = AtomicU64::new(0);
const ROW: [AtomicU64; DEPTH] = [ZERO; DEPTH];
static HASH: [AtomicU64; SLOTS] = [ZERO; SLOTS];
static COUNT: [AtomicU64; SLOTS] = [ZERO; SLOTS];
static FRAMES: [[AtomicU64; DEPTH]; SLOTS] = [ROW; SLOTS];
static LOST: AtomicU64 = ZERO;

#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn frame() -> usize {
    let fp: usize;
    unsafe {
        core::arch::asm!("mov {}, x29", out(reg) fp, options(nomem, nostack, preserves_flags))
    };
    fp
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn frame() -> usize {
    let fp: usize;
    unsafe {
        core::arch::asm!("mov {}, rbp", out(reg) fp, options(nomem, nostack, preserves_flags))
    };
    fp
}

/// The chain stops at a null or misaligned frame, a frame that does not
/// lie above the one before it (the stack grows down), or past 1 MiB.
fn walk(out: &mut [u64; DEPTH]) -> usize {
    let mut fp = frame();
    let mut n = 0;
    while n < DEPTH && fp != 0 && fp % 16 == 0 {
        let next = unsafe { *(fp as *const usize) };
        let ret = unsafe { *((fp + 8) as *const usize) };
        if ret == 0 {
            break;
        }
        out[n] = ret as u64;
        n += 1;
        if next <= fp || next - fp > 1 << 20 {
            break;
        }
        fp = next;
    }
    n
}

/// One allocation: its chain's count goes up by one.
#[inline(never)]
pub fn record() {
    let mut frames = [0u64; DEPTH];
    let n = walk(&mut frames);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &f in &frames[..n] {
        h = (h ^ f).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h |= 1;
    let mut i = h as usize & (SLOTS - 1);
    for _ in 0..PROBE {
        match HASH[i].compare_exchange(0, h, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => {
                for (slot, &f) in FRAMES[i].iter().zip(&frames) {
                    slot.store(f, Ordering::Relaxed);
                }
                COUNT[i].fetch_add(1, Ordering::Relaxed);
                return;
            }
            Err(cur) if cur == h => {
                COUNT[i].fetch_add(1, Ordering::Relaxed);
                return;
            }
            Err(_) => i = (i + 1) & (SLOTS - 1),
        }
    }
    LOST.fetch_add(1, Ordering::Relaxed);
}

fn put_hex(buf: &mut [u8], at: &mut usize, v: u64) {
    buf[*at] = b'0';
    buf[*at + 1] = b'x';
    *at += 2;
    let digits = (16 - v.leading_zeros() as usize / 4).max(1);
    for k in (0..digits).rev() {
        let d = ((v >> (k * 4)) & 0xf) as u8;
        buf[*at] = if d < 10 { b'0' + d } else { b'a' + d - 10 };
        *at += 1;
    }
}

fn put_dec(buf: &mut [u8], at: &mut usize, mut v: u64) {
    let mut digits = [0u8; 20];
    let mut n = 0;
    loop {
        digits[n] = b'0' + (v % 10) as u8;
        n += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    while n > 0 {
        n -= 1;
        buf[*at] = digits[n];
        *at += 1;
    }
}

fn put(buf: &mut [u8], at: &mut usize, s: &[u8]) {
    buf[*at..*at + s.len()].copy_from_slice(s);
    *at += s.len();
}

pub fn dump() {
    use torajs_syscall::census::write_line;
    let mut buf = [0u8; 64 + DEPTH * 20];
    let mut at = 0;
    put(&mut buf, &mut at, b"census-site-anchor ");
    put_hex(&mut buf, &mut at, record as fn() as usize as u64);
    put(&mut buf, &mut at, b"\n");
    write_line(&buf[..at]);
    for i in 0..SLOTS {
        let c = COUNT[i].load(Ordering::Relaxed);
        if c == 0 {
            continue;
        }
        at = 0;
        put(&mut buf, &mut at, b"census-site ");
        put_dec(&mut buf, &mut at, c);
        for f in &FRAMES[i] {
            let f = f.load(Ordering::Relaxed);
            if f == 0 {
                break;
            }
            put(&mut buf, &mut at, b" ");
            put_hex(&mut buf, &mut at, f);
        }
        put(&mut buf, &mut at, b"\n");
        write_line(&buf[..at]);
    }
    at = 0;
    put(&mut buf, &mut at, b"census-site-lost ");
    put_dec(&mut buf, &mut at, LOST.load(Ordering::Relaxed));
    put(&mut buf, &mut at, b"\n");
    write_line(&buf[..at]);
}
