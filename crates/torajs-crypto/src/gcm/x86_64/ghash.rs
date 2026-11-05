//! GHASH arithmetic on the PCLMULQDQ instructions: products in the
//! natural polynomial order and their reduction.
#![allow(unsafe_code)]

use core::arch::x86_64::*;

#[inline]
#[target_feature(enable = "pclmulqdq")]
fn clmul_lo(a: __m128i, b: __m128i) -> __m128i {
    _mm_clmulepi64_si128::<0x00>(a, b)
}

#[inline]
#[target_feature(enable = "pclmulqdq")]
fn clmul_hi(a: __m128i, b: __m128i) -> __m128i {
    _mm_clmulepi64_si128::<0x11>(a, b)
}

/// The XOR of the two halves, in the low lane.
#[inline]
#[target_feature(enable = "sse2")]
pub(super) fn fold(a: __m128i) -> __m128i {
    _mm_xor_si128(a, _mm_shuffle_epi32::<0x4e>(a))
}

/// `pshufb` tables: a nibble with its four bits reversed, placed in the
/// high and in the low half of a byte.
const REV_TO_HI: [u8; 16] = [
    0x00, 0x80, 0x40, 0xc0, 0x20, 0xa0, 0x60, 0xe0, 0x10, 0x90, 0x50, 0xd0, 0x30, 0xb0, 0x70, 0xf0,
];
const REV_TO_LO: [u8; 16] = [
    0x0, 0x8, 0x4, 0xc, 0x2, 0xa, 0x6, 0xe, 0x1, 0x9, 0x5, 0xd, 0x3, 0xb, 0x7, 0xf,
];

/// A GHASH block in natural order: the bits of every byte reversed.
#[inline]
#[target_feature(enable = "ssse3")]
pub(super) fn natural(b: __m128i) -> __m128i {
    // SAFETY: both tables are 16 bytes; `loadu` has no alignment
    // requirement.
    let (to_hi, to_lo) = unsafe {
        (
            _mm_loadu_si128(REV_TO_HI.as_ptr().cast()),
            _mm_loadu_si128(REV_TO_LO.as_ptr().cast()),
        )
    };
    let mask = _mm_set1_epi8(0x0f);
    let lo = _mm_and_si128(b, mask);
    let hi = _mm_and_si128(_mm_srli_epi16::<4>(b), mask);
    _mm_or_si128(_mm_shuffle_epi8(to_hi, lo), _mm_shuffle_epi8(to_lo, hi))
}

/// Unreduced sum of products: low, Karatsuba middle and high 128 bits.
#[derive(Clone, Copy)]
pub(super) struct Acc {
    lo: __m128i,
    mid: __m128i,
    hi: __m128i,
}

impl Acc {
    #[inline]
    #[target_feature(enable = "pclmulqdq")]
    pub(super) fn new(x: __m128i, h: __m128i, hf: __m128i) -> Acc {
        Acc {
            lo: clmul_lo(x, h),
            mid: clmul_lo(fold(x), hf),
            hi: clmul_hi(x, h),
        }
    }

    #[inline]
    #[target_feature(enable = "pclmulqdq")]
    pub(super) fn add(&mut self, x: __m128i, h: __m128i, hf: __m128i) {
        self.lo = _mm_xor_si128(self.lo, clmul_lo(x, h));
        self.mid = _mm_xor_si128(self.mid, clmul_lo(fold(x), hf));
        self.hi = _mm_xor_si128(self.hi, clmul_hi(x, h));
    }

    /// Combines the three products into 256 bits and reduces modulo
    /// `x^128 + x^7 + x^2 + x + 1`.
    #[inline]
    #[target_feature(enable = "pclmulqdq")]
    pub(super) fn reduce(self) -> __m128i {
        let mid = _mm_xor_si128(self.mid, _mm_xor_si128(self.lo, self.hi));
        let lo = _mm_xor_si128(self.lo, _mm_slli_si128::<8>(mid));
        let hi = _mm_xor_si128(self.hi, _mm_srli_si128::<8>(mid));
        let g = _mm_set_epi64x(0, 0x87);
        // x^192 = x^64 (x^7 + x^2 + x + 1)
        let t = _mm_clmulepi64_si128::<0x01>(hi, g);
        let lo = _mm_xor_si128(lo, _mm_slli_si128::<8>(t));
        let hi = _mm_xor_si128(hi, _mm_srli_si128::<8>(t));
        // x^128 = x^7 + x^2 + x + 1
        let u = _mm_clmulepi64_si128::<0x00>(hi, g);
        _mm_xor_si128(lo, u)
    }
}
