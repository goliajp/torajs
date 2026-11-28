//! A probe for what an operation leaves on the stack. It paints the stack
//! below the test's frame, runs one operation, and copies the words below
//! the stack pointer out with a loop written in assembly, so that no call
//! of the probe's own lands on them.
#![allow(unsafe_code)]

/// Words read below the stack pointer: 16 KiB.
pub(crate) const WORDS: usize = 2048;
pub(crate) const PAINT: u64 = 0xa5c3_5a3c_96e1_691e;

/// Copies the `WORDS` words below the stack pointer to `$out`, nearest
/// first.
macro_rules! below_sp_ {
    ($out:expr) => {
        // SAFETY: reads the thread's own stack below the stack pointer, which
        // is mapped (the thread stack extends far below these 16 KiB) and
        // which nothing else uses meanwhile; writes `WORDS` words to `$out`.
        unsafe {
            core::arch::asm!(
                "mov {p}, sp",
                "2:",
                "ldr {t}, [{p}, #-8]!",
                "str {t}, [{o}], #8",
                "subs {n}, {n}, #1",
                "b.ne 2b",
                p = out(reg) _,
                t = out(reg) _,
                o = inout(reg) $out => _,
                n = inout(reg) $crate::stack_probe::WORDS => _,
                options(nostack),
            )
        }
    };
}

/// Overwrites the stack the next call will run on.
#[inline(never)]
pub(crate) fn paint() {
    let mut s = [0u64; WORDS + 64];
    for w in &mut s {
        // SAFETY: `w` is a valid `u64` slot.
        unsafe { core::ptr::write_volatile(w, PAINT) };
    }
}

/// Puts `v` on the stack the way a spill would.
#[inline(never)]
pub(crate) fn spill(v: &[u64]) {
    let mut s = [0u64; 64];
    for (d, &x) in s.iter_mut().zip(v) {
        // SAFETY: `d` is a valid `u64` slot.
        unsafe { core::ptr::write_volatile(d, x) };
    }
}

/// Secret words found, and the depth in bytes the operation wrote to.
pub(crate) fn survey(seen: &[u64; WORDS], secrets: &[u64]) -> (usize, usize) {
    let found = seen.iter().filter(|w| secrets.contains(w)).count();
    let depth = seen
        .iter()
        .rposition(|&w| w != PAINT)
        .map_or(0, |i| 8 * (i + 1));
    (found, depth)
}

/// Runs `$op` on freshly painted stack, then copies the words below the
/// stack pointer to `$out`.
macro_rules! after_ {
    ($out:ident, $op:expr) => {{
        $crate::stack_probe::paint();
        let r = $op;
        $crate::stack_probe::below_sp!($out);
        r
    }};
}

pub(crate) use after_ as after;
pub(crate) use below_sp_ as below_sp;
