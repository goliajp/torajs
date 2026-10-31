//! SEC1 v2 §2.3.3 / §2.3.4 point encoding: `0x04 || x || y` (uncompressed)
//! and `0x02 / 0x03 || x` (compressed, the tag carrying the parity of y).
//! Encoded points are public, so decoding may branch on them.
#![forbid(unsafe_code)]

use super::Curve;
use super::point::{Projective, rhs};
use crate::ct::Choice;

/// Decodes an uncompressed or compressed point. Returns `None` for any
/// other length or tag (the one-byte encoding of the point at infinity
/// included), a coordinate of `p` or more, and a point not on the curve.
/// The returned point has `Z = 1`.
pub(crate) fn decode<C: Curve<N>, const N: usize>(bytes: &[u8]) -> Option<Projective<C, N>> {
    let f = &C::FIELD;
    let len = 8 * N;
    let (&tag, rest) = bytes.split_first()?;
    let (x, x_ok) = match (tag, rest.len()) {
        (0x04, l) if l == 2 * len => f.decode_be(&rest[..len]),
        (0x02 | 0x03, l) if l == len => f.decode_be(rest),
        _ => return None,
    };
    let x = f.enter_mont(&x);
    let (point, ok) = if tag == 0x04 {
        let (y, y_ok) = f.decode_be(&rest[len..]);
        let y = f.enter_mont(&y);
        let ok = x_ok & y_ok & Projective::<C, N>::on_curve(&x, &y);
        (Projective::from_affine(x, y), ok)
    } else {
        // p = 3 mod 4, so a square a has the root a^((p + 1) / 4); for a
        // non-square that value squares to -a instead, hence the check
        let a = rhs::<C, N>(&x);
        let y = f.pow_const(&a, &C::SQRT_EXP);
        let ok = x_ok & f.ct_eq(&f.sq(&y), &a);
        // the low bit of the tag is the wanted parity of y
        let flip = Choice::from_bit(f.leave_mont(&y)[0] as u8 ^ tag);
        (Projective::from_affine(x, y).neg(flip), ok)
    };
    ok.reveal().then_some(point)
}

/// Writes `0x04 || x || y` for affine coordinates in Montgomery form.
///
/// # Panics
///
/// Panics if `out.len() != 1 + 16 N`.
pub(crate) fn encode_uncompressed<C: Curve<N>, const N: usize>(
    x: &[u64; N],
    y: &[u64; N],
    out: &mut [u8],
) {
    let f = &C::FIELD;
    let len = 8 * N;
    assert_eq!(out.len(), 1 + 2 * len, "encode_uncompressed: length");
    out[0] = 0x04;
    f.encode_be(&f.leave_mont(x), &mut out[1..1 + len]);
    f.encode_be(&f.leave_mont(y), &mut out[1 + len..]);
}
