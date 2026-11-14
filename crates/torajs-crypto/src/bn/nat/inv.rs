//! Modular inversion by the binary extended Euclidean algorithm.
//! **Variable time**: only for values that reveal nothing, such as a
//! secret times a fresh random factor.
#![forbid(unsafe_code)]

use super::{MAX_LIMBS, Modulus, Nat};
use crate::bn::limb::{adc, sbb};
use crate::ct::zeroize::zeroize;

impl Modulus {
    /// `a^-1 mod m` for `a < m` by the binary extended Euclidean algorithm,
    /// `None` when `gcd(a, m) != 1`. **Variable time**: the caller must
    /// pass a value that reveals nothing, such as a secret times a fresh
    /// random factor.
    pub(crate) fn inv_vartime(&self, a: &Nat) -> Option<Nat> {
        let len = self.m.len;
        let m = &self.m.limbs[..len];
        let (mut u, mut v) = (a.limbs, self.m.limbs);
        let (mut x1, mut x2) = (Nat::one(len), Nat::ZERO);
        x2.len = len;
        let is_one = |w: &[u64; MAX_LIMBS]| w[0] == 1 && w[1..len].iter().all(|&x| x == 0);
        let is_zero = |w: &[u64; MAX_LIMBS]| w[..len].iter().all(|&x| x == 0);
        let mut result = None;
        if !is_zero(&u) {
            while !is_one(&u) && !is_one(&v) {
                halve_while_even(&mut u, &mut x1, m);
                halve_while_even(&mut v, &mut x2, m);
                if u[..len].iter().rev().ge(v[..len].iter().rev()) {
                    sub_in_place(&mut u[..len], &v[..len]);
                    x1 = self.sub_mod(&x1, &x2);
                } else {
                    sub_in_place(&mut v[..len], &u[..len]);
                    x2 = self.sub_mod(&x2, &x1);
                }
                if is_zero(&u) || is_zero(&v) {
                    break;
                }
            }
            if is_one(&u) {
                result = Some(x1);
            } else if is_one(&v) {
                result = Some(x2);
            }
        }
        // derived from a value that combines with a secret
        zeroize(&mut u);
        zeroize(&mut v);
        x1.wipe();
        x2.wipe();
        result
    }
}

/// Divides `w` (non-zero) by two until it is odd, halving `x` modulo the
/// odd `m` each time: `(x + m) / 2` when `x` is odd. Public values only.
fn halve_while_even(w: &mut [u64; MAX_LIMBS], x: &mut Nat, m: &[u64]) {
    let len = m.len();
    while w[0] & 1 == 0 {
        shr1(&mut w[..len], 0);
        let mut carry = 0;
        if x.limbs[0] & 1 == 1 {
            for (xi, &mi) in x.limbs[..len].iter_mut().zip(m) {
                (*xi, carry) = adc(*xi, mi, carry);
            }
        }
        shr1(&mut x.limbs[..len], carry);
    }
}

/// Shifts the little-endian limbs right by one bit, `top` entering at the
/// most significant end.
fn shr1(w: &mut [u64], top: u64) {
    let mut high = top;
    for x in w.iter_mut().rev() {
        let low = *x & 1;
        *x = (*x >> 1) | (high << 63);
        high = low;
    }
}

/// `a -= b` for `a >= b`.
fn sub_in_place(a: &mut [u64], b: &[u64]) {
    let mut borrow = 0;
    for (x, &y) in a.iter_mut().zip(b) {
        (*x, borrow) = sbb(*x, y, borrow);
    }
}
