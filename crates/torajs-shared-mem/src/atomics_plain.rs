//! The Atomics operations on a buffer that is not shared. Only one
//! thread can reach such a buffer, so plain unaligned reads and writes
//! give the specified result; no atomic instruction is needed.

use crate::width::{RmwOp, Width, apply, truncate};

/// The `w`-byte value at `p` in native byte order, zero-extended.
///
/// # Safety
///
/// `p..p + w` is readable; `p` need not be aligned.
#[inline]
pub unsafe fn load(p: *mut u8, w: Width) -> u64 {
    unsafe {
        match w {
            Width::W1 => p.read() as u64,
            Width::W2 => (p as *const u16).read_unaligned() as u64,
            Width::W4 => (p as *const u32).read_unaligned() as u64,
            Width::W8 => (p as *const u64).read_unaligned(),
        }
    }
}

/// Writes the low `w` bytes of `bits` at `p` in native byte order.
///
/// # Safety
///
/// `p..p + w` is writable; `p` need not be aligned.
#[inline]
pub unsafe fn store(p: *mut u8, w: Width, bits: u64) {
    unsafe {
        match w {
            Width::W1 => p.write(bits as u8),
            Width::W2 => (p as *mut u16).write_unaligned(bits as u16),
            Width::W4 => (p as *mut u32).write_unaligned(bits as u32),
            Width::W8 => (p as *mut u64).write_unaligned(bits),
        }
    }
}

/// Applies `op` with `operand` to the value at `p`; returns the old
/// value.
///
/// # Safety
///
/// As [`store`].
#[inline]
pub unsafe fn rmw(p: *mut u8, w: Width, op: RmwOp, operand: u64) -> u64 {
    unsafe {
        let old = load(p, w);
        store(p, w, apply(op, old, operand, w));
        old
    }
}

/// Writes `replacement` if the value at `p` equals `expected` (both
/// cut to `w`); returns the value read either way.
///
/// # Safety
///
/// As [`store`].
#[inline]
pub unsafe fn compare_exchange(p: *mut u8, w: Width, expected: u64, replacement: u64) -> u64 {
    unsafe {
        let old = load(p, w);
        if old == truncate(expected, w) {
            store(p, w, replacement);
        }
        old
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTHS: [Width; 3] = [Width::W2, Width::W4, Width::W8];

    fn buf() -> [u8; 17] {
        core::array::from_fn(|i| 0xA0 + i as u8)
    }

    #[test]
    fn odd_offsets_round_trip_and_leave_neighbours() {
        for w in WIDTHS {
            let mut b = buf();
            let p = unsafe { b.as_mut_ptr().add(3) };
            unsafe { store(p, w, 0x1122_3344_5566_7788) };
            assert_eq!(unsafe { load(p, w) }, 0x1122_3344_5566_7788 & w.mask());
            let fresh = buf();
            assert_eq!(b[..3], fresh[..3]);
            assert_eq!(b[3 + w.bytes()..], fresh[3 + w.bytes()..]);
        }
    }

    #[test]
    fn rmw_returns_old_and_writes_new() {
        for w in WIDTHS {
            let mut b = buf();
            let p = unsafe { b.as_mut_ptr().add(5) };
            unsafe { store(p, w, 10) };
            assert_eq!(unsafe { rmw(p, w, RmwOp::Add, 5) }, 10);
            assert_eq!(unsafe { load(p, w) }, 15);
            assert_eq!(unsafe { rmw(p, w, RmwOp::Sub, 16) }, 15);
            assert_eq!(unsafe { load(p, w) }, w.mask());
            assert_eq!(unsafe { rmw(p, w, RmwOp::And, 0xF0) }, w.mask());
            assert_eq!(unsafe { load(p, w) }, 0xF0);
            assert_eq!(unsafe { rmw(p, w, RmwOp::Exchange, 7) }, 0xF0);
            assert_eq!(unsafe { load(p, w) }, 7);
            let fresh = buf();
            assert_eq!(b[..5], fresh[..5]);
            assert_eq!(b[5 + w.bytes()..], fresh[5 + w.bytes()..]);
        }
    }

    #[test]
    fn compare_exchange_writes_only_on_match() {
        for w in WIDTHS {
            let mut b = buf();
            let p = unsafe { b.as_mut_ptr().add(1) };
            unsafe { store(p, w, 42) };
            assert_eq!(unsafe { compare_exchange(p, w, 42, 9) }, 42);
            assert_eq!(unsafe { load(p, w) }, 9);
            assert_eq!(unsafe { compare_exchange(p, w, 42, 1) }, 9);
            assert_eq!(unsafe { load(p, w) }, 9);
        }
    }
}
