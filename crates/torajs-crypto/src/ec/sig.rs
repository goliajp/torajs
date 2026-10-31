//! ECDSA signature verification (FIPS 186-5 §6.4.2, SEC1 v2 §4.1.4).
//!
//! Digests, signatures and public keys are public, so verification
//! branches on them and makes no constant-time claim. It still computes
//! `[u1] G + [u2] Q` with two calls of the constant-time [`scalar_mul`]
//! and one complete addition: that reuses the audited code and its
//! complete formulas, which are correct for every input, at about twice
//! the cost of one multiplication. A joint (Shamir) variable-time ladder
//! would be faster and is new code to get right; it belongs with the
//! precomputed generator table.
#![forbid(unsafe_code)]

use super::Curve;
use super::mul::scalar_mul;
use super::point::Projective;

/// Reads a big-endian scalar of exactly `8 N` bytes, or `None` unless it
/// lies in `[1, n - 1]`.
///
/// # Panics
///
/// Panics if `be.len() != 8 * N`.
pub(crate) fn decode_scalar<C: Curve<N>, const N: usize>(be: &[u8]) -> Option<[u64; N]> {
    let order = &C::ORDER;
    let (v, in_range) = order.decode_be(be);
    (in_range & !order.is_zero(&v)).reveal().then_some(v)
}

/// The integer formed by the leftmost `64 N` bits of `digest`, or by all
/// of a shorter digest (bits2int of FIPS 186-5 §6.4.2 for an order of
/// exactly `64 N` bits). It may be `n` or more.
pub(crate) fn digest_int<const N: usize>(digest: &[u8]) -> [u64; N] {
    let used = &digest[..digest.len().min(8 * N)];
    let mut e = [0u64; N];
    for (i, &b) in used.iter().rev().enumerate() {
        e[i / 8] |= u64::from(b) << (8 * (i % 8));
    }
    e
}

/// True when `(r, s)`, plain limbs in `[1, n - 1]`, is a signature of
/// `digest` under the public key `q`.
pub(crate) fn verify<C: Curve<N>, const N: usize>(
    q: &Projective<C, N>,
    digest: &[u8],
    r: &[u64; N],
    s: &[u64; N],
) -> bool {
    // digest_int truncates to 64 N bits, which is bitlen(n) only when the
    // top bit of n is set
    const { assert!(C::ORDER.modulus[N - 1] >> 63 == 1, "n must have 64 N bits") };
    let order = &C::ORDER;
    let e = digest_int::<N>(digest);
    // s^-1 in Montgomery form
    let w = order.pow_const(&order.enter_mont(s), &C::ORDER_INV_EXP);
    // a plain operand times a Montgomery-form one is the plain product;
    // any e below 2^(64 N) is a valid operand (see Mont::mul), so this is
    // also where e is reduced mod n
    let u1 = order.mul(&e, &w);
    let u2 = order.mul(r, &w);
    let p = scalar_mul(&Projective::GENERATOR, &u1).add(&scalar_mul(q, &u2));
    let f = &C::FIELD;
    if f.is_zero(&p.z).reveal() {
        return false;
    }
    let (x, _) = p.to_affine();
    // x < p < 2^(64 N); into and out of Montgomery form mod n reduces it
    let x = order.leave_mont(&order.enter_mont(&f.leave_mont(&x)));
    order.ct_eq(&x, r).reveal()
}
