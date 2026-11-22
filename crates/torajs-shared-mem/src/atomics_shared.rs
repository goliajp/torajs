//! The Atomics operations on shared bytes. Each one is a single
//! sequentially consistent instruction of the access's own width; a
//! narrow operation is never built from a wider one.

use crate::arch_aarch64::{w1, w2, w4, w8};
use crate::bytes::SharedBytes;
use crate::width::{RmwOp, Width};

macro_rules! by_width {
    ($w:expr, $m:ident :: $f:ident ( $($arg:expr),* )) => {
        match $w {
            Width::W1 => w1::$f($($arg),*),
            Width::W2 => w2::$f($($arg),*),
            Width::W4 => w4::$f($($arg),*),
            Width::W8 => w8::$f($($arg),*),
        }
    };
}

/// Applies `op` with `operand` to the element at `off`; returns the
/// old value, zero-extended.
///
/// # Safety
///
/// `off + w <= b.len()` and `off` is a multiple of `w`.
#[inline]
pub unsafe fn rmw(b: SharedBytes<'_>, off: usize, w: Width, op: RmwOp, operand: u64) -> u64 {
    debug_assert!(off + w.bytes() <= b.len() && off.is_multiple_of(w.bytes()));
    let p = b.at(off);
    unsafe {
        match op {
            RmwOp::Add => by_width!(w, m::add(p, operand)),
            RmwOp::Sub => by_width!(w, m::add(p, operand.wrapping_neg())),
            RmwOp::And => by_width!(w, m::clr(p, !operand)),
            RmwOp::Or => by_width!(w, m::set(p, operand)),
            RmwOp::Xor => by_width!(w, m::eor(p, operand)),
            RmwOp::Exchange => by_width!(w, m::swap(p, operand)),
        }
    }
}

/// Writes `replacement` if the element at `off` equals `expected` (both
/// cut to `w`); returns the value read either way.
///
/// # Safety
///
/// As [`rmw`].
#[inline]
pub unsafe fn compare_exchange(
    b: SharedBytes<'_>,
    off: usize,
    w: Width,
    expected: u64,
    replacement: u64,
) -> u64 {
    debug_assert!(off + w.bytes() <= b.len() && off.is_multiple_of(w.bytes()));
    let p = b.at(off);
    unsafe { by_width!(w, m::cas(p, expected, replacement)) }
}

/// `Atomics.load`: the element at `off`, zero-extended.
///
/// # Safety
///
/// As [`rmw`].
#[inline]
pub unsafe fn load(b: SharedBytes<'_>, off: usize, w: Width) -> u64 {
    debug_assert!(off + w.bytes() <= b.len() && off.is_multiple_of(w.bytes()));
    let p = b.at(off);
    unsafe { by_width!(w, m::load_sc(p)) }
}

/// `Atomics.store`: writes the low `w` bytes of `bits` at `off`.
///
/// # Safety
///
/// As [`rmw`].
#[inline]
pub unsafe fn store(b: SharedBytes<'_>, off: usize, w: Width, bits: u64) {
    debug_assert!(off + w.bytes() <= b.len() && off.is_multiple_of(w.bytes()));
    let p = b.at(off);
    unsafe { by_width!(w, m::store_sc(p, bits)) }
}

/// `Atomics.isLockFree(n)`: every width this crate supports is lock
/// free on aarch64 with LSE; any other size is not.
#[inline]
pub fn is_lock_free(n: f64) -> bool {
    n == 1.0 || n == 2.0 || n == 4.0 || n == 8.0
}

/// `Atomics.pause`: a spin-wait hint.
#[inline]
pub fn pause() {
    core::hint::spin_loop();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::width::apply;
    use core::ptr::NonNull;

    const WIDTHS: [Width; 4] = [Width::W1, Width::W2, Width::W4, Width::W8];
    const OPS: [RmwOp; 6] = [
        RmwOp::Add,
        RmwOp::Sub,
        RmwOp::And,
        RmwOp::Or,
        RmwOp::Xor,
        RmwOp::Exchange,
    ];

    #[repr(align(8))]
    struct Area([u8; 32]);

    fn view(a: &mut Area) -> SharedBytes<'_> {
        unsafe { SharedBytes::from_raw_parts(NonNull::new(a.0.as_mut_ptr()).unwrap(), 32) }
    }

    #[test]
    fn every_op_returns_old_and_stores_new() {
        let samples = [
            (0u64, 1u64),
            (u64::MAX, 1),
            (0x1234_5678_9ABC_DEF0, 0x0FF0_F00F_0FF0_F00F),
        ];
        for w in WIDTHS {
            for op in OPS {
                for (old, operand) in samples {
                    let mut a = Area([0; 32]);
                    let b = view(&mut a);
                    let off = 8;
                    unsafe { store(b, off, w, old) };
                    let got = unsafe { rmw(b, off, w, op, operand) };
                    assert_eq!(got, old & w.mask(), "{w:?} {op:?}");
                    let want = apply(op, old & w.mask(), operand, w);
                    assert_eq!(unsafe { load(b, off, w) }, want, "{w:?} {op:?}");
                    assert!(a.0[..8].iter().all(|&x| x == 0));
                    assert!(a.0[8 + w.bytes()..].iter().all(|&x| x == 0));
                }
            }
        }
    }

    #[test]
    fn compare_exchange_writes_only_on_match() {
        for w in WIDTHS {
            let mut a = Area([0; 32]);
            let b = view(&mut a);
            unsafe { store(b, 16, w, 42) };
            assert_eq!(unsafe { compare_exchange(b, 16, w, 42, 9) }, 42);
            assert_eq!(unsafe { load(b, 16, w) }, 9);
            assert_eq!(unsafe { compare_exchange(b, 16, w, 42, 1) }, 9);
            assert_eq!(unsafe { load(b, 16, w) }, 9);
        }
    }

    #[test]
    fn eight_threads_add_without_losing_updates() {
        use std::boxed::Box;
        use std::thread;
        use std::vec::Vec;

        for w in WIDTHS {
            let area = Box::into_raw(Box::new(Area([0; 32])));
            let addr = area as usize;
            let hs: Vec<_> = (0..8)
                .map(|_| {
                    thread::spawn(move || {
                        let base = NonNull::new(addr as *mut u8).unwrap();
                        let b = unsafe { SharedBytes::from_raw_parts(base, 32) };
                        for _ in 0..100_000 {
                            unsafe { rmw(b, 8, w, RmwOp::Add, 1) };
                        }
                    })
                })
                .collect();
            for h in hs {
                h.join().unwrap();
            }
            let b = view(unsafe { &mut *area });
            assert_eq!(unsafe { load(b, 8, w) }, 800_000 & w.mask(), "{w:?}");
            drop(unsafe { Box::from_raw(area) });
        }
    }

    #[test]
    fn lock_free_sizes() {
        for n in [1.0, 2.0, 4.0, 8.0] {
            assert!(is_lock_free(n));
        }
        for n in [3.0, 0.0, 16.0, f64::NAN] {
            assert!(!is_lock_free(n));
        }
        pause();
    }
}
