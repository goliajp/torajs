//! ECDSA signature generation (FIPS 186-5 §6.4.1) with RFC 6979 nonces.
//!
//! The private key and the nonce never decide a branch or an index: the
//! nonce is multiplied by the constant-time [`scalar_mul`](super::mul::scalar_mul),
//! inverted by Fermat's little theorem with a fixed exponent, and every
//! intermediate that depends on them is wiped. The only data-dependent
//! decisions are the rejections of RFC 6979 §3.2 step h (a candidate
//! outside `[1, n - 1]`, or `r = 0` or `s = 0`), each of which happens
//! with probability below `2^-32` and reveals nothing about the nonce
//! finally used.
#![forbid(unsafe_code)]

use super::Curve;
use super::mul::scalar_mul_affine;
use super::point::Projective;
use super::rfc6979::Nonces;
use super::sig::digest_int;
use crate::Digest;
use crate::ct::zeroize::zeroize;

/// Byte length of the largest supported scalar (P-384).
const MAX_SCALAR_LEN: usize = 48;

/// Signs `digest` with the private key `d` (plain limbs in `[1, n - 1]`)
/// and returns the plain limbs `(r, s)`. The nonces are RFC 6979 over
/// HMAC-`D`, with `extra` as the additional data `k'` of §3.6.
pub(crate) fn sign<C: Curve<N>, D: Digest, const N: usize>(
    d: &[u64; N],
    digest: &[u8],
    extra: Option<&[u8]>,
) -> ([u64; N], [u64; N]) {
    const { assert!(8 * N <= MAX_SCALAR_LEN, "scalar too wide") };
    // bits2int and digest_int keep 64 N bits, which is qlen only when the
    // top bit of n is set
    const { assert!(C::ORDER.modulus[N - 1] >> 63 == 1, "n must have 64 N bits") };
    let order = &C::ORDER;
    let len = 8 * N;
    let e = reduce::<C, N>(&digest_int::<N>(digest));
    let mut x = [0u8; MAX_SCALAR_LEN];
    let mut h = [0u8; MAX_SCALAR_LEN];
    order.encode_be(d, &mut x[..len]);
    order.encode_be(&e, &mut h[..len]);
    let mut nonces = Nonces::<D>::new(&x[..len], &h[..len], extra);
    zeroize(&mut x);
    let mut t = [0u8; MAX_SCALAR_LEN];
    let sig = sign_with_nonces::<C, N>(d, &e, |k| {
        nonces.next(&mut t[..len]);
        // bits2int: 8 N bytes are exactly qlen bits; out of range gives
        // zero, which the caller rejects
        let (v, _) = order.decode_be(&t[..len]);
        *k = v;
    });
    zeroize(&mut t);
    sig
}

/// `e mod n` for `e < 2^(64 N)`, through and out of Montgomery form.
fn reduce<C: Curve<N>, const N: usize>(e: &[u64; N]) -> [u64; N] {
    let order = &C::ORDER;
    order.leave_mont(&order.enter_mont(e))
}

/// The signing equations for the nonces `next_k` writes, tried in turn
/// until one is in `[1, n - 1]` and gives `r != 0` and `s != 0`. `e` is the
/// digest integer already reduced mod `n`.
pub(crate) fn sign_with_nonces<C: Curve<N>, const N: usize>(
    d: &[u64; N],
    e: &[u64; N],
    mut next_k: impl FnMut(&mut [u64; N]),
) -> ([u64; N], [u64; N]) {
    let order = &C::ORDER;
    let mut k = [0u64; N];
    loop {
        next_k(&mut k);
        // k = 0 gives the point at infinity and r = 0; the work is done
        // anyway so the rejection is the only decision taken
        let (r, s) = try_sign::<C, N>(d, e, &k);
        if (order.is_zero(&k) | order.is_zero(&r) | order.is_zero(&s)).reveal() {
            continue;
        }
        zeroize(&mut k);
        return (r, s);
    }
}

/// `r = x([k] G) mod n` and `s = k^-1 (e + r d) mod n` for one nonce `k`
/// below `n`; either may be zero. Kept out of line so the constant-time
/// audit sees the arithmetic on the key and the nonce apart from the HMAC
/// code.
#[inline(never)]
fn try_sign<C: Curve<N>, const N: usize>(
    d: &[u64; N],
    e: &[u64; N],
    k: &[u64; N],
) -> ([u64; N], [u64; N]) {
    let order = &C::ORDER;
    let (mut px, mut py) = scalar_mul_affine(&Projective::<C, N>::GENERATOR, k);
    // x < p < 2^(64 N), reduced mod n like the digest
    let r = reduce::<C, N>(&C::FIELD.leave_mont(&px));
    // k^-1 in Montgomery form; a plain operand times it is plain
    let mut km = order.enter_mont(k);
    let mut kinv = order.pow_const(&km, &C::ORDER_INV_EXP);
    let mut dm = order.enter_mont(d);
    let mut rd = order.mul(&r, &dm);
    let mut sum = order.add(e, &rd);
    let s = order.mul(&sum, &kinv);
    for v in [
        &mut px, &mut py, &mut km, &mut kinv, &mut dm, &mut rd, &mut sum,
    ] {
        zeroize(v);
    }
    (r, s)
}

#[cfg(test)]
mod tests {
    use super::{reduce, sign_with_nonces};
    use crate::ec::Curve;
    use crate::ec::mul::scalar_mul_affine;
    use crate::ec::point::Projective;
    use crate::p256::P256;

    #[test]
    fn zero_s_takes_the_next_nonce() {
        let order = &P256::ORDER;
        let d = [7u64, 0, 0, 0];
        let (k1, k2) = ([11u64, 0, 0, 0], [13u64, 0, 0, 0]);
        // with e = -r1 d, the first nonce gives s = e + r1 d = 0
        let (x, _) = scalar_mul_affine(&Projective::<P256, 4>::GENERATOR, &k1);
        let r1 = reduce::<P256, 4>(&P256::FIELD.leave_mont(&x));
        let r1d = order.mul(&r1, &order.enter_mont(&d));
        let e = order.sub(&[0; 4], &r1d);
        let mut calls = 0;
        let sig = sign_with_nonces::<P256, 4>(&d, &e, |k| {
            // a zero candidate (out of range) is skipped as well
            *k = [[0; 4], k1, k2][calls];
            calls += 1;
        });
        assert_eq!(calls, 3);
        let expect = sign_with_nonces::<P256, 4>(&d, &e, |k| *k = k2);
        assert_eq!(sig, expect);
        assert_ne!(sig.1, [0; 4]);
    }
}
