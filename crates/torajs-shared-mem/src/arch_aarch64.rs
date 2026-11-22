//! Every read and write of shared bytes, as one aarch64 instruction
//! in inline assembly.
//!
//! JS lets views of different widths overlap on one shared block, and
//! another thread may use any of them at any time. Two Rust atomic
//! accesses of different sizes that race are undefined behaviour, and
//! so is a plain read racing a write, so the shared bytes are never
//! touched through a Rust reference, a Rust atomic type or
//! `ptr::read`/`ptr::write`. An access inside `asm!` is opaque to the
//! compiler; its meaning is the processor's.
//!
//! All values travel as `u64`. A narrow load writes a `w` register,
//! which zero-extends; a narrow store or read-modify-write uses only
//! the low bits of its operand. The read-modify-write and
//! compare-and-swap forms are the LSE `...al` variants: acquire and
//! release, which is sequentially consistent on its own. `ldar` and
//! `stlr` give the sequentially consistent load and store.

use crate::width::Width;

macro_rules! width_prims {
    ($m:ident, $sfx:literal, $r:literal, $step:literal) => {
        pub(crate) mod $m {
            use core::arch::asm;

            /// Plain load, for unordered element reads.
            #[inline(always)]
            pub(crate) unsafe fn load(p: *mut u8) -> u64 {
                let v: u64;
                unsafe {
                    asm!(concat!("ldr", $sfx, " {v:", $r, "}, [{p}]"),
                        p = in(reg) p, v = out(reg) v, options(nostack))
                };
                v
            }

            /// Plain store, for unordered element writes.
            #[inline(always)]
            pub(crate) unsafe fn store(p: *mut u8, v: u64) {
                unsafe {
                    asm!(concat!("str", $sfx, " {v:", $r, "}, [{p}]"),
                        p = in(reg) p, v = in(reg) v, options(nostack))
                };
            }

            /// Sequentially consistent load.
            #[inline(always)]
            pub(crate) unsafe fn load_sc(p: *mut u8) -> u64 {
                let v: u64;
                unsafe {
                    asm!(concat!("ldar", $sfx, " {v:", $r, "}, [{p}]"),
                        p = in(reg) p, v = out(reg) v, options(nostack))
                };
                v
            }

            /// Sequentially consistent store.
            #[inline(always)]
            pub(crate) unsafe fn store_sc(p: *mut u8, v: u64) {
                unsafe {
                    asm!(concat!("stlr", $sfx, " {v:", $r, "}, [{p}]"),
                        p = in(reg) p, v = in(reg) v, options(nostack))
                };
            }

            /// Exchange; returns the old value.
            #[inline(always)]
            pub(crate) unsafe fn swap(p: *mut u8, v: u64) -> u64 {
                let old: u64;
                unsafe {
                    asm!(concat!("swpal", $sfx, " {v:", $r, "}, {old:", $r, "}, [{p}]"),
                        p = in(reg) p, v = in(reg) v, old = out(reg) old, options(nostack))
                };
                old
            }

            /// Compare and swap; returns the value read. There is no
            /// spurious failure.
            #[inline(always)]
            pub(crate) unsafe fn cas(p: *mut u8, expected: u64, new: u64) -> u64 {
                let mut cur = expected;
                unsafe {
                    asm!(concat!("casal", $sfx, " {cur:", $r, "}, {new:", $r, "}, [{p}]"),
                        p = in(reg) p, cur = inout(reg) cur, new = in(reg) new,
                        options(nostack))
                };
                cur
            }

            width_prims!(@rmw $sfx, $r, add, "ldaddal");
            width_prims!(@rmw $sfx, $r, clr, "ldclral");
            width_prims!(@rmw $sfx, $r, set, "ldsetal");
            width_prims!(@rmw $sfx, $r, eor, "ldeoral");

            /// Copies `n` units from shared `s` to private `d`.
            #[inline(always)]
            pub(crate) unsafe fn copy_out(s: *mut u8, d: *mut u8, n: usize) {
                width_prims!(@copy $sfx, $r, $step, s, d, n);
            }

            /// Copies `n` units from private `d` to shared `s`.
            #[inline(always)]
            pub(crate) unsafe fn copy_in(s: *mut u8, d: *mut u8, n: usize) {
                width_prims!(@copy $sfx, $r, $step, d, s, n);
            }

            /// Copies `n` units from shared `s` to shared `d`, lowest
            /// address first.
            #[inline(always)]
            pub(crate) unsafe fn copy_fwd(s: *mut u8, d: *mut u8, n: usize) {
                width_prims!(@copy $sfx, $r, $step, s, d, n);
            }

            /// Copies the `n` units that end just below shared `s_end` to
            /// the `n` units that end just below shared `d_end`, highest
            /// address first.
            #[inline(always)]
            pub(crate) unsafe fn copy_back(s_end: *mut u8, d_end: *mut u8, n: usize) {
                width_prims!(@copy_back $sfx, $r, $step, s_end, d_end, n);
            }
        }
    };
    (@rmw $sfx:literal, $r:literal, $name:ident, $insn:literal) => {
        /// Atomic read-modify-write; returns the old value.
        #[inline(always)]
        pub(crate) unsafe fn $name(p: *mut u8, v: u64) -> u64 {
            let old: u64;
            unsafe {
                asm!(concat!($insn, $sfx, " {v:", $r, "}, {old:", $r, "}, [{p}]"),
                    p = in(reg) p, v = in(reg) v, old = out(reg) old, options(nostack))
            };
            old
        }
    };
    (@copy $sfx:literal, $r:literal, $step:literal, $from:ident, $to:ident, $n:ident) => {
        // one loop in one block: the unit size is the element width, so a
        // racing write of that width is seen whole or not at all
        unsafe {
            asm!(
                "2:",
                "cbz {n}, 3f",
                concat!("ldr", $sfx, " {t:", $r, "}, [{from}], #", $step),
                concat!("str", $sfx, " {t:", $r, "}, [{to}], #", $step),
                "sub {n}, {n}, #1",
                "b 2b",
                "3:",
                from = inout(reg) $from => _,
                to = inout(reg) $to => _,
                n = inout(reg) $n => _,
                t = out(reg) _,
                options(nostack),
            )
        };
    };
    (@copy_back $sfx:literal, $r:literal, $step:literal, $from:ident, $to:ident, $n:ident) => {
        // the mirror of `@copy`: both pointers start one past the end and
        // step down before each access
        unsafe {
            asm!(
                "2:",
                "cbz {n}, 3f",
                concat!("ldr", $sfx, " {t:", $r, "}, [{from}, #-", $step, "]!"),
                concat!("str", $sfx, " {t:", $r, "}, [{to}, #-", $step, "]!"),
                "sub {n}, {n}, #1",
                "b 2b",
                "3:",
                from = inout(reg) $from => _,
                to = inout(reg) $to => _,
                n = inout(reg) $n => _,
                t = out(reg) _,
                options(nostack),
            )
        };
    };
}

width_prims!(w1, "b", "w", "1");
width_prims!(w2, "h", "w", "2");
width_prims!(w4, "", "w", "4");
width_prims!(w8, "", "x", "8");

/// Direction of a copy between shared and private bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dir {
    /// Shared to private.
    Out,
    /// Private to shared.
    In,
}

/// Copies `n` 8-byte words between `shared` and `private`.
///
/// # Safety
///
/// Both ranges are valid for `8 * n` bytes and do not overlap;
/// `shared` is 8-aligned.
#[inline]
pub(crate) unsafe fn copy_words(shared: *mut u8, private: *mut u8, n: usize, dir: Dir) {
    unsafe {
        match dir {
            Dir::Out => w8::copy_out(shared, private, n),
            Dir::In => w8::copy_in(shared, private, n),
        }
    }
}

/// Copies `n` units of `w` bytes between `shared` and `private`.
///
/// # Safety
///
/// Both ranges are valid for `w * n` bytes and do not overlap;
/// `shared` is aligned to `w`.
#[inline]
pub(crate) unsafe fn copy_units(shared: *mut u8, private: *mut u8, n: usize, w: Width, dir: Dir) {
    unsafe {
        match (w, dir) {
            (Width::W1, Dir::Out) => w1::copy_out(shared, private, n),
            (Width::W1, Dir::In) => w1::copy_in(shared, private, n),
            (Width::W2, Dir::Out) => w2::copy_out(shared, private, n),
            (Width::W2, Dir::In) => w2::copy_in(shared, private, n),
            (Width::W4, Dir::Out) => w4::copy_out(shared, private, n),
            (Width::W4, Dir::In) => w4::copy_in(shared, private, n),
            (Width::W8, Dir::Out) => w8::copy_out(shared, private, n),
            (Width::W8, Dir::In) => w8::copy_in(shared, private, n),
        }
    }
}

/// Copies `n` units of `w` bytes from shared `src` to shared `dst`,
/// lowest address first, or highest address first when `back`.
///
/// # Safety
///
/// Both ranges are valid for `w * n` bytes and aligned to `w`. When the
/// ranges overlap, `back` holds exactly when `dst` is above `src`.
#[inline]
pub(crate) unsafe fn copy_shared_units(src: *mut u8, dst: *mut u8, n: usize, w: Width, back: bool) {
    let len = n * w.bytes();
    unsafe {
        let (se, de) = (src.add(len), dst.add(len));
        match (w, back) {
            (Width::W1, false) => w1::copy_fwd(src, dst, n),
            (Width::W1, true) => w1::copy_back(se, de, n),
            (Width::W2, false) => w2::copy_fwd(src, dst, n),
            (Width::W2, true) => w2::copy_back(se, de, n),
            (Width::W4, false) => w4::copy_fwd(src, dst, n),
            (Width::W4, true) => w4::copy_back(se, de, n),
            (Width::W8, false) => w8::copy_fwd(src, dst, n),
            (Width::W8, true) => w8::copy_back(se, de, n),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[repr(align(8))]
    struct Cell([u8; 16]);

    macro_rules! prim_tests {
        ($name:ident, $m:ident, $mask:expr) => {
            #[test]
            fn $name() {
                let mask: u64 = $mask;
                let mut c = Cell([0xEE; 16]);
                let p = unsafe { c.0.as_mut_ptr().add(8) };
                let a: u64 = 0x8877_6655_4433_2211 & mask;
                let b: u64 = 0x0F0F_0F0F_0F0F_0F0F & mask;
                unsafe {
                    $m::store(p, 0xFFFF_FFFF_FFFF_FF00 | a);
                    assert_eq!($m::load(p), (0xFFFF_FFFF_FFFF_FF00 | a) & mask);
                    $m::store_sc(p, a);
                    assert_eq!($m::load_sc(p), a);
                    assert_eq!($m::swap(p, b), a);
                    assert_eq!($m::load(p), b);
                    // cas: a mismatch leaves memory alone, a match writes
                    assert_eq!($m::cas(p, a, 1), b);
                    assert_eq!($m::load(p), b);
                    assert_eq!($m::cas(p, b, a), b);
                    assert_eq!($m::load(p), a);
                    assert_eq!($m::add(p, 1), a);
                    assert_eq!($m::load(p), a.wrapping_add(1) & mask);
                    $m::store(p, mask);
                    assert_eq!($m::add(p, 1), mask);
                    assert_eq!($m::load(p), 0);
                    $m::store(p, a);
                    // clr with the operand inverted is a bitwise and
                    assert_eq!($m::clr(p, !b), a);
                    assert_eq!($m::load(p), a & b);
                    $m::store(p, a);
                    assert_eq!($m::set(p, b), a);
                    assert_eq!($m::load(p), a | b);
                    $m::store(p, a);
                    assert_eq!($m::eor(p, b), a);
                    assert_eq!($m::load(p), a ^ b);
                }
                let w = (mask.count_ones() / 8) as usize;
                assert!(c.0[..8].iter().all(|&x| x == 0xEE));
                assert!(c.0[8 + w..].iter().all(|&x| x == 0xEE));
            }
        };
    }

    prim_tests!(width_1_primitives, w1, 0xFF);
    prim_tests!(width_2_primitives, w2, 0xFFFF);
    prim_tests!(width_4_primitives, w4, 0xFFFF_FFFF);
    prim_tests!(width_8_primitives, w8, u64::MAX);

    #[repr(align(8))]
    struct Big([u8; 4096 + 16]);

    unsafe fn copy(shared: *mut u8, private: *mut u8, n: usize, w: Width, dir: Dir) {
        unsafe {
            if w == Width::W8 {
                copy_words(shared, private, n, dir)
            } else {
                copy_units(shared, private, n, w, dir)
            }
        }
    }

    #[test]
    fn copies_match_a_bytewise_copy() {
        for len in [0usize, 8, 16, 4096] {
            for w in [Width::W1, Width::W2, Width::W4, Width::W8] {
                let mut shared = Big([0; 4096 + 16]);
                for (i, b) in shared.0.iter_mut().enumerate() {
                    *b = (i * 7 + 3) as u8;
                }
                let mut private = std::vec![0u8; len + 8];
                let n = len / w.bytes();
                let (s, d) = (shared.0.as_mut_ptr(), private.as_mut_ptr());
                unsafe { copy(s, d, n, w, Dir::Out) };
                assert_eq!(private[..len], shared.0[..len]);
                assert!(private[len..].iter().all(|&x| x == 0));

                for (i, b) in private.iter_mut().enumerate() {
                    *b = (i * 13 + 1) as u8;
                }
                let before = shared.0;
                let (s, d) = (shared.0.as_mut_ptr(), private.as_mut_ptr());
                unsafe { copy(s, d, n, w, Dir::In) };
                assert_eq!(shared.0[..len], private[..len]);
                assert_eq!(shared.0[len..], before[len..]);
            }
        }
    }

    /// Runs the mixed-width path; it cannot prove the absence of
    /// undefined behaviour, only that the instructions cooperate.
    #[test]
    fn mixed_widths_on_one_cell() {
        use std::boxed::Box;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::thread;

        let cell = Box::into_raw(Box::new(Cell([0; 16])));
        let addr = cell as usize;
        let done = Arc::new(AtomicBool::new(false));
        let adder = thread::spawn(move || {
            for _ in 0..100_000 {
                unsafe { w4::add(addr as *mut u8, 1) };
            }
        });
        let d1 = done.clone();
        let reader = thread::spawn(move || {
            while !d1.load(Ordering::Relaxed) {
                for i in 0..4 {
                    unsafe { w1::load((addr + i) as *mut u8) };
                }
            }
        });
        let d2 = done.clone();
        let copier = thread::spawn(move || {
            let mut out = [0u8; 8];
            while !d2.load(Ordering::Relaxed) {
                unsafe { copy_words(addr as *mut u8, out.as_mut_ptr(), 1, Dir::Out) };
            }
        });
        adder.join().unwrap();
        done.store(true, Ordering::Relaxed);
        reader.join().unwrap();
        copier.join().unwrap();
        assert_eq!(unsafe { w4::load(addr as *mut u8) }, 100_000);
        drop(unsafe { Box::from_raw(cell) });
    }
}
