//! Natural numbers with a run-time number of 64-bit limbs, up to
//! [`MAX_LIMBS`], and Montgomery arithmetic modulo such a number.
//!
//! This is the RSA counterpart of [`Mont`](super::Mont): the modulus size
//! is only known at run time, so the limbs live in a fixed-capacity array
//! with a length, on the stack. Multiplication is the same CIOS algorithm
//! over a slice. The functions of this file other than [`Modulus::mont_mul`]
//! take public values (RSA public keys and signatures) and may branch on
//! them; `mont_mul` and the functions of the `secret` module also run on
//! private keys and never branch on or index by operand values. Lengths
//! (in limbs) are public everywhere.
#![forbid(unsafe_code)]

mod inv;
mod secret;

use core::cmp::Ordering;

use super::limb::{adc, mac, sbb};
use crate::ct::{Choice, cmov};

/// Capacity in limbs: 4096 bits.
pub(crate) const MAX_LIMBS: usize = 64;

/// A natural number of `len` little-endian limbs. Limbs at `len` and above
/// are always zero, so two values compare equal exactly when their limbs
/// and lengths do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Nat {
    limbs: [u64; MAX_LIMBS],
    len: usize,
}

impl Nat {
    pub(crate) const ZERO: Nat = Nat {
        limbs: [0; MAX_LIMBS],
        len: 0,
    };

    /// Decodes a big-endian integer, ignoring leading zero bytes; the
    /// length is the fewest limbs that hold the value (0 for zero). `None`
    /// when the value needs more than [`MAX_LIMBS`] limbs.
    pub(crate) fn from_be_bytes(bytes: &[u8]) -> Option<Nat> {
        let start = bytes.iter().position(|&b| b != 0).unwrap_or(bytes.len());
        let bytes = &bytes[start..];
        if bytes.len() > 8 * MAX_LIMBS {
            return None;
        }
        let mut n = Nat::ZERO;
        n.len = bytes.len().div_ceil(8);
        for (limb, chunk) in n.limbs.iter_mut().zip(bytes.rchunks(8)) {
            let mut word = [0u8; 8];
            word[8 - chunk.len()..].copy_from_slice(chunk);
            *limb = u64::from_be_bytes(word);
        }
        Some(n)
    }

    /// Encodes the value big-endian into all of `out`, left-padded with
    /// zeros.
    ///
    /// # Panics
    ///
    /// Panics if the value does not fit in `out.len()` bytes.
    pub(crate) fn encode_be(&self, out: &mut [u8]) {
        assert!(
            self.bits() <= 8 * out.len(),
            "encode_be: value does not fit"
        );
        // i counts bytes from the least significant end
        for (i, o) in out.iter_mut().rev().enumerate().take(8 * MAX_LIMBS) {
            *o = (self.limbs[i / 8] >> (8 * (i % 8))) as u8;
        }
        let pad = out.len().saturating_sub(8 * MAX_LIMBS);
        out[..pad].fill(0);
    }

    /// The bit length: the position of the highest set bit plus one, 0 for
    /// zero.
    pub(crate) fn bits(&self) -> usize {
        match self.limbs[..self.len].iter().rposition(|&w| w != 0) {
            Some(i) => 64 * i + 64 - self.limbs[i].leading_zeros() as usize,
            None => 0,
        }
    }

    /// True when the value is odd.
    pub(crate) fn is_odd(&self) -> bool {
        self.limbs[0] & 1 == 1
    }

    /// Compares the values, whatever the lengths. Not `Ord::cmp`: `==`
    /// also compares the lengths, so an `Ord` impl would disagree with it.
    pub(crate) fn cmp_value(&self, other: &Nat) -> Ordering {
        // limbs past either length are zero, so the full arrays compare
        // like the values
        self.limbs.iter().rev().cmp(other.limbs.iter().rev())
    }

    /// `2 a mod m` for `a < m`, both of `m.len` limbs.
    fn double_mod(&mut self, m: &Nat) {
        let len = m.len;
        let mut d = [0u64; MAX_LIMBS];
        let mut top = 0;
        for (di, &ai) in d[..len].iter_mut().zip(&self.limbs[..len]) {
            *di = (ai << 1) | top;
            top = ai >> 63;
        }
        self.sub_if_not_below(&d, top, m);
    }

    /// Sets `self` to `(hi : t) - m` when that is not negative and to `t`
    /// otherwise, without branching on the values. The caller guarantees
    /// `(hi : t) < 2m` and that the limbs of `t` from `m.len` up are zero.
    fn sub_if_not_below(&mut self, t: &[u64; MAX_LIMBS], hi: u64, m: &Nat) {
        let len = m.len;
        let mut s = [0u64; MAX_LIMBS];
        let mut borrow = 0;
        for (si, (&ti, &mi)) in s[..len].iter_mut().zip(t.iter().zip(&m.limbs)) {
            (*si, borrow) = sbb(ti, mi, borrow);
        }
        let (_, borrow) = sbb(hi, 0, borrow);
        self.limbs = *t;
        cmov(
            !Choice::from_bit(borrow as u8),
            &mut self.limbs[..len],
            &s[..len],
        );
        self.len = len;
    }
}

/// An odd modulus `m > 1` with its Montgomery constants, `R = 2^(64 len)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Modulus {
    m: Nat,
    /// `-m^-1 mod 2^64`.
    m0inv: u64,
    /// `R^2 mod m`.
    rr: Nat,
}

impl Modulus {
    /// The constants for `m`, which must be odd and greater than one and
    /// have no zero top limb (as [`Nat::from_be_bytes`] returns it).
    ///
    /// # Panics
    ///
    /// Panics if `m` is even, one, or has a zero top limb.
    pub(crate) fn new(m: &Nat) -> Modulus {
        assert!(
            m.limbs[0] & 1 == 1 && m.bits() > 1 && m.bits() > 64 * m.len - 64,
            "modulus must be odd, above one, with a nonzero top limb"
        );
        let m = *m;
        // Newton's iteration doubles the correct low bits; m * m = 1 mod 8
        // for odd m, so x = m starts with 3 and five steps reach 96 >= 64
        let m0 = m.limbs[0];
        let mut x = m0;
        for _ in 0..5 {
            x = x.wrapping_mul(2u64.wrapping_sub(m0.wrapping_mul(x)));
        }
        let mut md = Modulus {
            m,
            m0inv: x.wrapping_neg(),
            rr: Nat::ZERO,
        };
        md.rr = md.compute_rr();
        md
    }

    /// `R^2 mod m` with additions and Montgomery squarings only. With
    /// `[2^j]` for `2^j R mod m`, the Montgomery form of `2^j`: doubling
    /// takes `[2^j]` to `[2^(j+1)]` and squaring takes it to `[2^(2j)]`, so
    /// walking the bits of `log2 R` from the top reaches
    /// `[2^(log2 R)] = R^2 mod m`.
    fn compute_rr(&self) -> Nat {
        let m = &self.m;
        let log_r = 64 * m.len;
        // [1] = R mod m: 2^(bits - 1) is below m, double up to 2^(64 len)
        let top = m.bits() - 1;
        let mut x = Nat::ZERO;
        x.len = m.len;
        x.limbs[top / 64] = 1 << (top % 64);
        for _ in top..log_r {
            x.double_mod(m);
        }
        for bit in (0..usize::BITS - log_r.leading_zeros()).rev() {
            x = self.mont_mul(&x, &x);
            if (log_r >> bit) & 1 == 1 {
                x.double_mod(m);
            }
        }
        x
    }

    /// The modulus.
    pub(crate) fn modulus(&self) -> &Nat {
        &self.m
    }

    /// `a b R^-1 mod m`, coarsely integrated operand scanning (CIOS), the
    /// algorithm of `Mont::mul` over `len` limbs. Both operands have the
    /// modulus's length; one is below `m` and the other below `R`.
    pub(crate) fn mont_mul(&self, a: &Nat, b: &Nat) -> Nat {
        let len = self.m.len;
        let p = &self.m.limbs[..len];
        let a = &a.limbs[..len];
        let mut t = [0u64; MAX_LIMBS];
        let mut hi = 0u64;
        for &bi in &b.limbs[..len] {
            let mut c = 0;
            for (tj, &aj) in t[..len].iter_mut().zip(a) {
                (*tj, c) = mac(aj, bi, *tj, c);
            }
            let (s, top) = adc(hi, c, 0);
            // m makes t + m p divisible by 2^64; the low word is dropped
            let m = t[0].wrapping_mul(self.m0inv);
            let (_, mut c) = mac(m, p[0], t[0], 0);
            for j in 1..len {
                (t[j - 1], c) = mac(m, p[j], t[j], c);
            }
            let (s, c2) = adc(s, c, 0);
            t[len - 1] = s;
            // t < a + p < 2R after every round, so the extra word is 0 or 1
            hi = top + c2;
        }
        let mut r = Nat::ZERO;
        r.sub_if_not_below(&t, hi, &self.m);
        r
    }

    /// `x^e mod m` for `x < m` and `e > 0`, by left-to-right square and
    /// multiply. The exponent is public and decides the operations.
    ///
    /// # Panics
    ///
    /// Panics if `e` is zero.
    pub(crate) fn pow_pub(&self, x: &Nat, e: u64) -> Nat {
        assert!(e > 0, "pow_pub: zero exponent");
        let mut x = *x;
        x.len = self.m.len;
        let xm = self.mont_mul(&x, &self.rr);
        let mut acc = xm;
        for bit in (0..63 - e.leading_zeros()).rev() {
            acc = self.mont_mul(&acc, &acc);
            if (e >> bit) & 1 == 1 {
                acc = self.mont_mul(&acc, &xm);
            }
        }
        let mut one = Nat::ZERO;
        one.len = self.m.len;
        one.limbs[0] = 1;
        self.mont_mul(&acc, &one)
    }
}

#[cfg(test)]
#[path = "nat_tests.rs"]
mod tests;
