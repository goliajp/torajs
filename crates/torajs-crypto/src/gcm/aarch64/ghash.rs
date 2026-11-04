//! GHASH arithmetic on the PMULL instructions: products in the natural
//! polynomial order, their reduction, and the powers of the hash key.
#![allow(unsafe_code)]

use core::arch::aarch64::*;

use super::WIDE;

/// `H^1..H^8` in registers, each with the XOR of its halves in lane 0 for
/// the Karatsuba middle product.
pub(super) struct Powers {
    h: [uint64x2_t; WIDE],
    fold: [uint64x2_t; WIDE],
}

#[inline]
#[target_feature(enable = "aes")]
fn pmull_lo(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t {
    vreinterpretq_u64_p128(vmull_p64(vgetq_lane_u64::<0>(a), vgetq_lane_u64::<0>(b)))
}

#[inline]
#[target_feature(enable = "aes")]
fn pmull_hi(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t {
    vreinterpretq_u64_p128(vmull_high_p64(
        vreinterpretq_p64_u64(a),
        vreinterpretq_p64_u64(b),
    ))
}

#[inline]
#[target_feature(enable = "aes")]
pub(super) fn fold(a: uint64x2_t) -> uint64x2_t {
    veorq_u64(a, vextq_u64::<1>(a, a))
}

/// A GHASH block in natural order.
#[inline]
#[target_feature(enable = "aes")]
pub(super) fn natural(b: uint8x16_t) -> uint64x2_t {
    vreinterpretq_u64_u8(vrbitq_u8(b))
}

/// Unreduced sum of products: low, Karatsuba middle and high 128 bits.
#[derive(Clone, Copy)]
pub(super) struct Acc {
    lo: uint64x2_t,
    mid: uint64x2_t,
    hi: uint64x2_t,
}

impl Acc {
    #[inline]
    #[target_feature(enable = "aes")]
    pub(super) fn new(x: uint64x2_t, h: uint64x2_t, hf: uint64x2_t) -> Acc {
        Acc {
            lo: pmull_lo(x, h),
            mid: pmull_lo(fold(x), hf),
            hi: pmull_hi(x, h),
        }
    }

    #[inline]
    #[target_feature(enable = "aes")]
    fn add(&mut self, x: uint64x2_t, h: uint64x2_t, hf: uint64x2_t) {
        self.lo = veorq_u64(self.lo, pmull_lo(x, h));
        self.mid = veorq_u64(self.mid, pmull_lo(fold(x), hf));
        self.hi = veorq_u64(self.hi, pmull_hi(x, h));
    }

    /// Combines the three products into 256 bits and reduces modulo
    /// `x^128 + x^7 + x^2 + x + 1`.
    #[inline]
    #[target_feature(enable = "aes")]
    pub(super) fn reduce(self) -> uint64x2_t {
        let zero = vdupq_n_u64(0);
        let mid = veorq_u64(self.mid, veorq_u64(self.lo, self.hi));
        let lo = veorq_u64(self.lo, vextq_u64::<1>(zero, mid));
        let hi = veorq_u64(self.hi, vextq_u64::<1>(mid, zero));
        let g = 0x87;
        // x^192 = x^64 (x^7 + x^2 + x + 1)
        let t = vreinterpretq_u64_p128(vmull_p64(vgetq_lane_u64::<1>(hi), g));
        let lo = veorq_u64(lo, vextq_u64::<1>(zero, t));
        let hi = veorq_u64(hi, vextq_u64::<1>(t, zero));
        // x^128 = x^7 + x^2 + x + 1
        let u = vreinterpretq_u64_p128(vmull_p64(vgetq_lane_u64::<0>(hi), g));
        veorq_u64(lo, u)
    }
}

impl Powers {
    #[inline]
    #[target_feature(enable = "aes")]
    pub(super) fn load(h: &[[u64; 2]; WIDE]) -> Powers {
        let mut p = Powers {
            h: [vdupq_n_u64(0); WIDE],
            fold: [vdupq_n_u64(0); WIDE],
        };
        for (i, hi) in h.iter().enumerate() {
            // SAFETY: the pointer addresses two `u64`s.
            p.h[i] = unsafe { vld1q_u64(hi.as_ptr()) };
            p.fold[i] = fold(p.h[i]);
        }
        p
    }

    /// `(y ^ x[0]) * H^N ^ x[1] * H^(N-1) ^ ... ^ x[N-1] * H`, one
    /// reduction.
    #[inline]
    #[target_feature(enable = "aes")]
    pub(super) fn hash<const N: usize>(&self, y: uint64x2_t, x: &[uint64x2_t; N]) -> uint64x2_t {
        let mut acc = Acc::new(veorq_u64(y, x[0]), self.h[N - 1], self.fold[N - 1]);
        for (i, &xi) in x.iter().enumerate().skip(1) {
            acc.add(xi, self.h[N - 1 - i], self.fold[N - 1 - i]);
        }
        acc.reduce()
    }
}
