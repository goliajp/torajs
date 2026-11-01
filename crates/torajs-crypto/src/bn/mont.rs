//! Montgomery arithmetic modulo an odd `N`-limb modulus.
//!
//! Limbs are little-endian (`[0]` is the least significant word). Every
//! operation takes and returns values below the modulus (`mul` also takes
//! one operand below `R`, see its documentation); the modulus and
//! the exponent of [`Mont::pow_const`] are public, every other operand may
//! be secret and never decides a branch or an index.
#![forbid(unsafe_code)]

use super::limb::{adc, mac, sbb};
use crate::ct::{Choice, cmov, ct_eq_words, ct_select};

/// The constants of Montgomery arithmetic modulo `modulus`, with
/// `R = 2^(64 N)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mont<const N: usize> {
    /// The odd modulus `p`.
    pub(crate) modulus: [u64; N],
    /// `-p^-1 mod 2^64`.
    pub(crate) m0inv: u64,
    /// `R^2 mod p`, the factor [`Mont::enter_mont`] multiplies by.
    pub(crate) r2: [u64; N],
    /// `R mod p`, one in Montgomery form.
    pub(crate) one: [u64; N],
}

/// `2 a mod p` for `a < p`. Only [`Mont::new`] calls it, on public values.
const fn double_mod<const N: usize>(a: [u64; N], p: &[u64; N]) -> [u64; N] {
    let mut d = [0u64; N];
    let mut top = 0;
    let mut i = 0;
    while i < N {
        d[i] = (a[i] << 1) | top;
        top = a[i] >> 63;
        i += 1;
    }
    let mut s = [0u64; N];
    let mut borrow = 0;
    let mut i = 0;
    while i < N {
        (s[i], borrow) = sbb(d[i], p[i], borrow);
        i += 1;
    }
    // 2a < 2p, so 2a - p fits when it does not borrow past the top bit
    if top == 1 || borrow == 0 { s } else { d }
}

impl<const N: usize> Mont<N> {
    /// Derives the constants from an odd modulus `p > 1`; meant for `const`
    /// items, where a bad modulus fails the build.
    ///
    /// `R^2 mod p` is computed rather than written out: the derivation is
    /// 128 N modular doublings at compile time, and a constant that is
    /// derived cannot disagree with the modulus it belongs to. The tests
    /// check it against values computed independently.
    pub(crate) const fn new(modulus: [u64; N]) -> Self {
        assert!(N > 0 && modulus[0] & 1 == 1, "modulus must be odd");
        let mut big = false;
        let mut i = 1;
        while i < N {
            big |= modulus[i] != 0;
            i += 1;
        }
        assert!(big || modulus[0] > 1, "modulus must exceed 1");
        // Newton's iteration doubles the correct low bits; p * p = 1 mod 8
        // for odd p, so x = p starts with 3 and five steps reach 96 >= 64
        let p0 = modulus[0];
        let mut x = p0;
        let mut k = 0;
        while k < 5 {
            x = x.wrapping_mul(2u64.wrapping_sub(p0.wrapping_mul(x)));
            k += 1;
        }
        let mut one = [0u64; N];
        one[0] = 1;
        // 1 < p, so doubling it 64 N times gives R mod p, and 64 N more
        // give R^2 mod p
        let mut k = 0;
        while k < 64 * N {
            one = double_mod(one, &modulus);
            k += 1;
        }
        let mut r2 = one;
        let mut k = 0;
        while k < 64 * N {
            r2 = double_mod(r2, &modulus);
            k += 1;
        }
        Mont {
            modulus,
            m0inv: x.wrapping_neg(),
            r2,
            one,
        }
    }

    /// Subtracts `p` from `(hi : t)` when the result does not go negative.
    /// The caller guarantees `(hi : t) < 2p`.
    #[inline(always)]
    fn reduce_once(&self, t: &mut [u64; N], hi: u64) {
        let mut d = [0u64; N];
        let mut borrow = 0;
        for (di, (&ti, &pi)) in d.iter_mut().zip(t.iter().zip(&self.modulus)) {
            (*di, borrow) = sbb(ti, pi, borrow);
        }
        let (_, borrow) = sbb(hi, 0, borrow);
        cmov(!Choice::from_bit(borrow as u8), t, &d);
    }

    /// `a b R^-1 mod p`, coarsely integrated operand scanning (CIOS): each
    /// word of `b` is multiplied in and one word of the modulus multiple is
    /// shifted out before the next, so the accumulator stays `N + 2` words.
    ///
    /// The product is also exact when one operand is any value below `R`
    /// and the other is below `p`: the result before the final subtraction
    /// is `(a b + m p) / R` with `m < R`, still below `2 p`.
    pub(crate) fn mul(&self, a: &[u64; N], b: &[u64; N]) -> [u64; N] {
        let p = &self.modulus;
        let mut t = [0u64; N];
        let mut hi = 0u64;
        for &bi in b {
            let mut c = 0;
            for (tj, &aj) in t.iter_mut().zip(a) {
                (*tj, c) = mac(aj, bi, *tj, c);
            }
            let (s, top) = adc(hi, c, 0);
            // m makes t + m p divisible by 2^64; the low word is dropped
            let m = t[0].wrapping_mul(self.m0inv);
            let (_, mut c) = mac(m, p[0], t[0], 0);
            for j in 1..N {
                (t[j - 1], c) = mac(m, p[j], t[j], c);
            }
            let (s, c2) = adc(s, c, 0);
            t[N - 1] = s;
            // t < a + p < 2R after every round, so the extra word is 0 or 1
            hi = top + c2;
        }
        self.reduce_once(&mut t, hi);
        t
    }

    /// `a^2 R^-1 mod p`.
    pub(crate) fn sq(&self, a: &[u64; N]) -> [u64; N] {
        self.mul(a, a)
    }

    /// `a^(2^k)` in Montgomery form: `k` squarings in a row, for a public
    /// count `k`. Addition chains for fixed exponents are built from these
    /// runs and [`Mont::mul`].
    pub(crate) fn sq_n(&self, a: &[u64; N], k: u32) -> [u64; N] {
        let mut r = *a;
        for _ in 0..k {
            r = self.sq(&r);
        }
        r
    }

    /// `a^(2^k) b` in Montgomery form, one step of an addition chain:
    /// shift the exponent built so far left by `k` bits and add the
    /// exponent of `b`.
    pub(crate) fn sq_n_mul(&self, a: &[u64; N], k: u32, b: &[u64; N]) -> [u64; N] {
        self.mul(&self.sq_n(a, k), b)
    }

    /// `a + b mod p`.
    pub(crate) fn add(&self, a: &[u64; N], b: &[u64; N]) -> [u64; N] {
        let mut s = [0u64; N];
        let mut carry = 0;
        for (si, (&ai, &bi)) in s.iter_mut().zip(a.iter().zip(b)) {
            (*si, carry) = adc(ai, bi, carry);
        }
        self.reduce_once(&mut s, carry);
        s
    }

    /// `a - b mod p`.
    pub(crate) fn sub(&self, a: &[u64; N], b: &[u64; N]) -> [u64; N] {
        let mut d = [0u64; N];
        let mut borrow = 0;
        for (di, (&ai, &bi)) in d.iter_mut().zip(a.iter().zip(b)) {
            (*di, borrow) = sbb(ai, bi, borrow);
        }
        let mut e = [0u64; N];
        let mut carry = 0;
        for (ei, (&di, &pi)) in e.iter_mut().zip(d.iter().zip(&self.modulus)) {
            (*ei, carry) = adc(di, pi, carry);
        }
        cmov(Choice::from_bit(borrow as u8), &mut d, &e);
        d
    }

    /// Decodes a big-endian integer of exactly `8 N` bytes (the length is
    /// public). The choice is false when the value is `p` or more; the
    /// returned value is then zero.
    ///
    /// # Panics
    ///
    /// Panics if `bytes.len() != 8 * N`.
    pub(crate) fn decode_be(&self, bytes: &[u8]) -> ([u64; N], Choice) {
        assert_eq!(bytes.len(), 8 * N, "decode_be: length mismatch");
        let mut a = [0u64; N];
        for (ai, chunk) in a.iter_mut().zip(bytes.rchunks_exact(8)) {
            *ai = u64::from_be_bytes(chunk.try_into().unwrap());
        }
        let mut borrow = 0;
        for (&ai, &pi) in a.iter().zip(&self.modulus) {
            (_, borrow) = sbb(ai, pi, borrow);
        }
        // a < p exactly when a - p borrows
        let ok = Choice::from_bit(borrow as u8);
        cmov(!ok, &mut a, &[0u64; N]);
        (a, ok)
    }

    /// Encodes `a` big-endian into exactly `8 N` bytes.
    ///
    /// # Panics
    ///
    /// Panics if `out.len() != 8 * N`.
    pub(crate) fn encode_be(&self, a: &[u64; N], out: &mut [u8]) {
        assert_eq!(out.len(), 8 * N, "encode_be: length mismatch");
        for (&ai, chunk) in a.iter().zip(out.rchunks_exact_mut(8)) {
            chunk.copy_from_slice(&ai.to_be_bytes());
        }
    }

    /// `a R mod p`, the Montgomery form of `a`.
    pub(crate) fn enter_mont(&self, a: &[u64; N]) -> [u64; N] {
        self.mul(a, &self.r2)
    }

    /// `a R^-1 mod p`, the plain value of a Montgomery-form `a`.
    pub(crate) fn leave_mont(&self, a: &[u64; N]) -> [u64; N] {
        let mut unit = [0u64; N];
        unit[0] = 1;
        self.mul(a, &unit)
    }

    /// `a^e` in Montgomery form, for a public exponent `e` (little-endian
    /// limbs). The loop runs over all `64 N` bits of `e`, leading zeros
    /// included; every bit costs one squaring and one multiplication whose
    /// result is kept by a masked move, so the running time depends only on
    /// `N`, never on `a` or `e`.
    pub(crate) fn pow_const(&self, a: &[u64; N], e: &[u64; N]) -> [u64; N] {
        let mut r = self.one;
        for &word in e.iter().rev() {
            for bit in (0..64).rev() {
                r = self.sq(&r);
                let t = self.mul(&r, a);
                cmov(Choice::from_bit((word >> bit) as u8), &mut r, &t);
            }
        }
        r
    }

    /// True when `a` is zero (in either form: zero maps to zero).
    pub(crate) fn is_zero(&self, a: &[u64; N]) -> Choice {
        ct_eq_words(a, &[0u64; N])
    }

    /// True when `a == b`.
    pub(crate) fn ct_eq(&self, a: &[u64; N], b: &[u64; N]) -> Choice {
        ct_eq_words(a, b)
    }

    /// `a` when `c` is true, `b` otherwise.
    pub(crate) fn select(&self, c: Choice, a: &[u64; N], b: &[u64; N]) -> [u64; N] {
        let mut r = [0u64; N];
        for (ri, (&ai, &bi)) in r.iter_mut().zip(a.iter().zip(b)) {
            *ri = ct_select(c, ai, bi);
        }
        r
    }
}
