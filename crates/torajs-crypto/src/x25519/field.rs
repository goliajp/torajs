//! Arithmetic in GF(2^255 - 19).
//!
//! An element is five unsigned limbs in radix 2^51. Every operation that
//! returns an element leaves each limb below 2^52, which keeps the limb
//! products of [`Fe::mul`] and [`Fe::square`], times 19, inside a `u128`.
//! Values are only fully reduced in [`Fe::to_bytes`]; no limb value ever
//! decides a branch.
#![forbid(unsafe_code)]

use crate::ct::{Choice, ct_select};

const MASK51: u64 = (1 << 51) - 1;

/// 4p, limb by limb, so `a + 4p - b` never underflows for limbs below 2^53.
const FOUR_P: [u64; 5] = [
    4 * ((1 << 51) - 19),
    4 * MASK51,
    4 * MASK51,
    4 * MASK51,
    4 * MASK51,
];

#[derive(Clone, Copy)]
pub(super) struct Fe(pub(super) [u64; 5]);

fn le64(b: &[u8]) -> u64 {
    u64::from_le_bytes(b.try_into().unwrap())
}

/// Propagates carries once around the limbs; the carry out of the top
/// limb wraps to the bottom times 19 (2^255 = 19 mod p).
fn carry(mut l: [u64; 5]) -> Fe {
    let c = l[0] >> 51;
    l[0] &= MASK51;
    l[1] += c;
    let c = l[1] >> 51;
    l[1] &= MASK51;
    l[2] += c;
    let c = l[2] >> 51;
    l[2] &= MASK51;
    l[3] += c;
    let c = l[3] >> 51;
    l[3] &= MASK51;
    l[4] += c;
    let c = l[4] >> 51;
    l[4] &= MASK51;
    l[0] += c * 19;
    Fe(l)
}

/// Carries five `u128` column sums down to limbs below 2^52.
fn carry_wide(r: [u128; 5]) -> Fe {
    let mut l = [0u64; 5];
    let mut c = 0u128;
    for (limb, col) in l.iter_mut().zip(r) {
        let t = col + c;
        *limb = t as u64 & MASK51;
        c = t >> 51;
    }
    // c < 2^61, so l[0] + 19c fits a u128 and its carry fits a u64
    let t = u128::from(l[0]) + c * 19;
    l[0] = t as u64 & MASK51;
    l[1] += (t >> 51) as u64;
    Fe(l)
}

fn m(a: u64, b: u64) -> u128 {
    u128::from(a) * u128::from(b)
}

impl Fe {
    pub(super) const ZERO: Fe = Fe([0; 5]);
    pub(super) const ONE: Fe = Fe([1, 0, 0, 0, 0]);

    /// Decodes a little-endian u-coordinate. The top bit is ignored and a
    /// value of p or more is accepted and reduced, as RFC 7748 §5 asks.
    pub(super) fn from_bytes(b: &[u8; 32]) -> Fe {
        Fe([
            le64(&b[0..8]) & MASK51,
            (le64(&b[6..14]) >> 3) & MASK51,
            (le64(&b[12..20]) >> 6) & MASK51,
            (le64(&b[19..27]) >> 1) & MASK51,
            (le64(&b[24..32]) >> 12) & MASK51,
        ])
    }

    /// Encodes the fully reduced value, little-endian.
    pub(super) fn to_bytes(self) -> [u8; 32] {
        let [mut l0, mut l1, mut l2, mut l3, mut l4] = carry(self.0).0;
        // the value h is now below 2p; q = 1 exactly when h >= p, that is
        // when h + 19 carries out of bit 255
        let mut q = (l0 + 19) >> 51;
        q = (l1 + q) >> 51;
        q = (l2 + q) >> 51;
        q = (l3 + q) >> 51;
        q = (l4 + q) >> 51;
        // h - qp = h + 19q - q * 2^255; the 2^255 is the carry dropped
        // from the top limb
        l0 += 19 * q;
        l1 += l0 >> 51;
        l0 &= MASK51;
        l2 += l1 >> 51;
        l1 &= MASK51;
        l3 += l2 >> 51;
        l2 &= MASK51;
        l4 += l3 >> 51;
        l3 &= MASK51;
        l4 &= MASK51;
        let words = [
            l0 | (l1 << 51),
            (l1 >> 13) | (l2 << 38),
            (l2 >> 26) | (l3 << 25),
            (l3 >> 39) | (l4 << 12),
        ];
        let mut out = [0u8; 32];
        for (chunk, w) in out.as_chunks_mut::<8>().0.iter_mut().zip(words) {
            *chunk = w.to_le_bytes();
        }
        out
    }

    pub(super) fn add(self, rhs: Fe) -> Fe {
        let (a, b) = (self.0, rhs.0);
        carry([
            a[0] + b[0],
            a[1] + b[1],
            a[2] + b[2],
            a[3] + b[3],
            a[4] + b[4],
        ])
    }

    pub(super) fn sub(self, rhs: Fe) -> Fe {
        let (a, b) = (self.0, rhs.0);
        carry([
            a[0] + FOUR_P[0] - b[0],
            a[1] + FOUR_P[1] - b[1],
            a[2] + FOUR_P[2] - b[2],
            a[3] + FOUR_P[3] - b[3],
            a[4] + FOUR_P[4] - b[4],
        ])
    }

    pub(super) fn mul(self, rhs: Fe) -> Fe {
        let [a0, a1, a2, a3, a4] = self.0;
        let [b0, b1, b2, b3, b4] = rhs.0;
        let (b1_19, b2_19, b3_19, b4_19) = (b1 * 19, b2 * 19, b3 * 19, b4 * 19);
        carry_wide([
            m(a0, b0) + m(a1, b4_19) + m(a2, b3_19) + m(a3, b2_19) + m(a4, b1_19),
            m(a0, b1) + m(a1, b0) + m(a2, b4_19) + m(a3, b3_19) + m(a4, b2_19),
            m(a0, b2) + m(a1, b1) + m(a2, b0) + m(a3, b4_19) + m(a4, b3_19),
            m(a0, b3) + m(a1, b2) + m(a2, b1) + m(a3, b0) + m(a4, b4_19),
            m(a0, b4) + m(a1, b3) + m(a2, b2) + m(a3, b1) + m(a4, b0),
        ])
    }

    pub(super) fn square(self) -> Fe {
        let [a0, a1, a2, a3, a4] = self.0;
        let (d0, d1, d2, d3) = (2 * a0, 2 * a1, 2 * a2, 2 * a3);
        let (a3_19, a4_19) = (a3 * 19, a4 * 19);
        carry_wide([
            m(a0, a0) + m(d1, a4_19) + m(d2, a3_19),
            m(d0, a1) + m(d2, a4_19) + m(a3, a3_19),
            m(d0, a2) + m(a1, a1) + m(d3, a4_19),
            m(d0, a3) + m(d1, a2) + m(a4, a4_19),
            m(d0, a4) + m(d1, a3) + m(a2, a2),
        ])
    }

    /// Multiplies by a constant below 2^32.
    pub(super) fn mul_small(self, k: u32) -> Fe {
        let k = u64::from(k);
        let a = self.0;
        carry_wide([m(a[0], k), m(a[1], k), m(a[2], k), m(a[3], k), m(a[4], k)])
    }

    /// Squares `k` times; `k` is a public constant.
    fn square_n(self, k: u32) -> Fe {
        let mut x = self;
        for _ in 0..k {
            x = x.square();
        }
        x
    }

    /// Returns `self^(p-2)`: the inverse of a non-zero value, zero for
    /// zero. The chain of 254 squarings and 11 multiplications is fixed.
    pub(super) fn invert(self) -> Fe {
        let z2 = self.square();
        let z9 = z2.square_n(2).mul(self);
        let z11 = z9.mul(z2);
        let z_5_0 = z11.square().mul(z9); // z^(2^5 - 1)
        let z_10_0 = z_5_0.square_n(5).mul(z_5_0);
        let z_20_0 = z_10_0.square_n(10).mul(z_10_0);
        let z_40_0 = z_20_0.square_n(20).mul(z_20_0);
        let z_50_0 = z_40_0.square_n(10).mul(z_10_0);
        let z_100_0 = z_50_0.square_n(50).mul(z_50_0);
        let z_200_0 = z_100_0.square_n(100).mul(z_100_0);
        let z_250_0 = z_200_0.square_n(50).mul(z_50_0);
        // 2^255 - 2^5 + 11 = p - 2
        z_250_0.square_n(5).mul(z11)
    }

    /// Swaps `a` and `b` when `swap` is true, touching both either way.
    pub(super) fn cswap(swap: Choice, a: &mut Fe, b: &mut Fe) {
        for (x, y) in a.0.iter_mut().zip(b.0.iter_mut()) {
            let (nx, ny) = (ct_select(swap, *y, *x), ct_select(swap, *x, *y));
            *x = nx;
            *y = ny;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// p - 1, which is -1.
    const P_MINUS_1: [u8; 32] = {
        let mut b = [0xff; 32];
        b[0] = 0xec;
        b[31] = 0x7f;
        b
    };

    #[test]
    fn encoding_reduces() {
        assert_eq!(Fe::from_bytes(&P_MINUS_1).to_bytes(), P_MINUS_1);
        let mut p_plus_5 = P_MINUS_1;
        p_plus_5[0] = 0xf2;
        let mut five = [0u8; 32];
        five[0] = 5;
        assert_eq!(Fe::from_bytes(&p_plus_5).to_bytes(), five);
        // the top bit is masked off
        let mut top = five;
        top[31] = 0x80;
        assert_eq!(Fe::from_bytes(&top).to_bytes(), five);
        // 2^255 - 1 = p + 18
        let mut eighteen = [0u8; 32];
        eighteen[0] = 18;
        assert_eq!(Fe::from_bytes(&[0xff; 32]).to_bytes(), eighteen);
    }

    #[test]
    fn arithmetic_identities() {
        let x = Fe::from_bytes(&[0x5a; 32]);
        let minus_one = Fe::from_bytes(&P_MINUS_1);
        assert_eq!(x.mul(minus_one).add(x).to_bytes(), [0; 32]);
        assert_eq!(x.sub(x).to_bytes(), [0; 32]);
        assert_eq!(Fe::ZERO.sub(x).add(x).to_bytes(), [0; 32]);
        assert_eq!(x.square().to_bytes(), x.mul(x).to_bytes());
        assert_eq!(x.mul(x.invert()).to_bytes(), Fe::ONE.to_bytes());
        assert_eq!(minus_one.square().to_bytes(), Fe::ONE.to_bytes());
        assert_eq!(Fe::ZERO.invert().to_bytes(), [0; 32]);
        assert_eq!(x.mul_small(3).to_bytes(), x.add(x).add(x).to_bytes());
    }
}
