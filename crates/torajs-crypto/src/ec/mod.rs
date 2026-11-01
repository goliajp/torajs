//! Arithmetic on short Weierstrass curves `y^2 = x^3 - 3x + b` over a
//! prime field with `p = 3 mod 4`, generic over the curve constants: point
//! addition and doubling, SEC1 point encoding, constant-time scalar
//! multiplication, and ECDSA signing (with RFC 6979 nonces) and verification
//! with its DER signature encoding.
#![forbid(unsafe_code)]

pub(crate) mod comb;
pub(crate) mod der;
pub(crate) mod keys;
pub(crate) mod mul;
pub(crate) mod point;
pub(crate) mod rfc6979;
pub(crate) mod sec1;
pub(crate) mod sig;
pub(crate) mod sign;
pub(crate) mod signature;

use core::fmt;

use crate::bn::Mont;

/// The constants of one curve with `a = -3`, its coordinates and scalars
/// both `N` limbs wide.
pub(crate) trait Curve<const N: usize>: Copy + fmt::Debug {
    /// Arithmetic modulo the field prime `p`.
    const FIELD: Mont<N>;
    /// Arithmetic modulo the group order `n`.
    const ORDER: Mont<N>;
    /// The curve constant `b`, in Montgomery form.
    const B: [u64; N];
    /// The affine coordinates of the generator, in Montgomery form.
    const GX: [u64; N];
    /// See [`Curve::GX`].
    const GY: [u64; N];
    /// `p - 2`, the exponent of field inversion by Fermat's little theorem.
    const INV_EXP: [u64; N] = minus_two(&Self::FIELD.modulus);
    /// `(p + 1) / 4`, the exponent that gives a square root when
    /// `p = 3 mod 4`.
    const SQRT_EXP: [u64; N] = plus_one_quarter(&Self::FIELD.modulus);
    /// `n - 2`, the exponent of inversion modulo the group order.
    const ORDER_INV_EXP: [u64; N] = minus_two(&Self::ORDER.modulus);

    /// `a^-1 mod p` for a Montgomery-form `a` (zero gives zero), in
    /// Montgomery form and constant time. The default raises `a` to
    /// [`Curve::INV_EXP`] bit by bit; a curve overrides it with a fixed
    /// addition chain for the same exponent. A new curve that keeps the
    /// default puts `Mont::pow_const` back on the constant-time audit list,
    /// which today has no copy of it on a secret path.
    fn field_inv(a: &[u64; N]) -> [u64; N] {
        Self::FIELD.pow_const(a, &Self::INV_EXP)
    }

    /// `a^-1 mod n` for a Montgomery-form `a` (zero gives zero); see
    /// [`Curve::field_inv`], with [`Curve::ORDER_INV_EXP`].
    fn order_inv(a: &[u64; N]) -> [u64; N] {
        Self::ORDER.pow_const(a, &Self::ORDER_INV_EXP)
    }

    /// `[k] G` for a secret scalar `k` below `2^(64 N)`, in constant time.
    /// The default is the variable-base multiplication; a curve with a
    /// precomputed table of generator multiples overrides it.
    fn mul_base(k: &[u64; N]) -> point::Projective<Self, N> {
        mul::scalar_mul(&point::Projective::GENERATOR, k)
    }
}

/// `p - 2` for an odd `p > 2`.
const fn minus_two<const N: usize>(p: &[u64; N]) -> [u64; N] {
    let mut r = *p;
    let mut sub = 2;
    let mut i = 0;
    while i < N {
        let (d, borrow) = r[i].overflowing_sub(sub);
        r[i] = d;
        sub = borrow as u64;
        i += 1;
    }
    r
}

/// `(p + 1) / 4` for `p = 3 mod 4` below `2^(64 N) - 1`.
const fn plus_one_quarter<const N: usize>(p: &[u64; N]) -> [u64; N] {
    assert!(p[0] & 3 == 3, "p must be 3 mod 4");
    let mut r = *p;
    let mut carry = 1;
    let mut i = 0;
    while i < N {
        let (s, c) = r[i].overflowing_add(carry);
        r[i] = s;
        carry = c as u64;
        i += 1;
    }
    let mut i = 0;
    while i < N {
        let hi = if i + 1 < N { r[i + 1] << 62 } else { 0 };
        r[i] = (r[i] >> 2) | hi;
        i += 1;
    }
    r
}
