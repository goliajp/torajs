//! Test-only reference arithmetic on little-endian limb vectors
//! (schoolbook product, bit-by-bit shift-and-subtract reduction), shared
//! by the [`Mont`] and `Nat` tests, and a randomized comparison of [`Mont`]
//! against it.

use super::Mont;
use std::vec;
use std::vec::Vec;

/// `p - k` for `0 < k < p`, computed on a copy of the modulus.
pub(super) fn minus<const N: usize>(m: &Mont<N>, k: u64) -> [u64; N] {
    let mut v = m.modulus;
    let mut kk = [0u64; N];
    kk[0] = k;
    sub_in_place(&mut v, &kk);
    v
}

fn ge(a: &[u64], b: &[u64]) -> bool {
    a.iter().rev().cmp(b.iter().rev()) != core::cmp::Ordering::Less
}

fn sub_in_place(a: &mut [u64], b: &[u64]) {
    let mut borrow = false;
    for (x, &y) in a.iter_mut().zip(b) {
        let (d, b1) = x.overflowing_sub(y);
        let (d, b2) = d.overflowing_sub(u64::from(borrow));
        *x = d;
        borrow = b1 || b2;
    }
}

pub(super) fn slow_mod(x: &[u64], p: &[u64]) -> Vec<u64> {
    let mut pp = p.to_vec();
    pp.push(0);
    let mut r = vec![0u64; p.len() + 1];
    for i in (0..x.len() * 64).rev() {
        let mut bit = (x[i / 64] >> (i % 64)) & 1;
        for w in r.iter_mut() {
            let out = *w >> 63;
            *w = (*w << 1) | bit;
            bit = out;
        }
        if ge(&r, &pp) {
            sub_in_place(&mut r, &pp);
        }
    }
    r.truncate(p.len());
    r
}

pub(super) fn schoolbook(a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut r = vec![0u64; a.len() + b.len()];
    for (i, &ai) in a.iter().enumerate() {
        let mut c = 0u128;
        for (j, &bj) in b.iter().enumerate() {
            let t = u128::from(ai) * u128::from(bj) + u128::from(r[i + j]) + c;
            r[i + j] = t as u64;
            c = t >> 64;
        }
        r[i + b.len()] = c as u64;
    }
    r
}

/// `a + b` as `a.len() + 1` limbs, for `a.len() == b.len()`.
fn add_wide(a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut sum = a.to_vec();
    sum.push(0);
    let mut c = 0u128;
    for (s, &bi) in sum.iter_mut().zip(b) {
        let t = u128::from(*s) + u128::from(bi) + c;
        *s = t as u64;
        c = t >> 64;
    }
    sum[a.len()] = c as u64;
    sum
}

/// Checks that `mul(a, b)` is below p and that `mul(a, b) R = a b mod p`,
/// with the product and both reductions done by the reference.
pub(super) fn check_mul<const N: usize>(m: &Mont<N>, a: &[u64; N], b: &[u64; N], what: &str) {
    let p = &m.modulus[..];
    let prod = m.mul(a, b);
    assert!(!ge(&prod, p), "mul not reduced, {what}");
    let mut shifted = vec![0u64; N];
    shifted.extend_from_slice(&prod);
    assert_eq!(
        slow_mod(&shifted, p),
        slow_mod(&schoolbook(a, b), p),
        "mul, {what}"
    );
}

pub(super) struct XorShift(pub(super) u64);

impl XorShift {
    pub(super) fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A value below p: p - 1 - (small) when `top`, to reach the top of the
    /// range that uniform words rarely hit, a uniform one otherwise.
    fn below<const N: usize>(&mut self, m: &Mont<N>, top: bool) -> [u64; N] {
        if top {
            return minus(m, 1 + self.next() % 4);
        }
        let mut w = [0u64; N];
        w.iter_mut().for_each(|x| *x = self.next());
        slow_mod(&w, &m.modulus).try_into().unwrap()
    }
}

/// Compares `mul`, `enter_mont` / `leave_mont`, `add` and `sub` with the
/// reference on 1000 inputs drawn from a fixed-seed xorshift. In every ten
/// cases one has only `a` near p, one only `b`, and one both.
pub(super) fn random_against_reference<const N: usize>(m: &Mont<N>, seed: u64) {
    let mut rng = XorShift(seed);
    let p = &m.modulus[..];
    for k in 0..1000 {
        let a = rng.below(m, matches!(k % 10, 7 | 9));
        let b = rng.below(m, matches!(k % 10, 8 | 9));
        let ab = slow_mod(&schoolbook(&a, &b), p);
        check_mul(m, &a, &b, &std::format!("case {k}"));
        let (am, bm) = (m.enter_mont(&a), m.enter_mont(&b));
        assert_eq!(
            m.leave_mont(&m.mul(&am, &bm))[..],
            ab[..],
            "enter_mont, case {k}"
        );
        assert_eq!(
            m.add(&a, &b)[..],
            slow_mod(&add_wide(&a, &b), p)[..],
            "add, case {k}"
        );
        // a - b mod p = (a + p - b) mod p, and a + p - b >= 0 since b < p
        let mut d = add_wide(&a, p);
        let mut bw = b.to_vec();
        bw.push(0);
        sub_in_place(&mut d, &bw);
        assert_eq!(m.sub(&a, &b)[..], slow_mod(&d, p)[..], "sub, case {k}");
    }
}
