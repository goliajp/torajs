//! The P-256 domain parameters (FIPS 186-5 / SP 800-186 §3.2.1.3,
//! secp256r1), as little-endian 64-bit limbs.
#![forbid(unsafe_code)]

use super::table_data::{ROUNDS, TABLE, TABLES};
use crate::bn::Mont;
use crate::ec::Curve;
use crate::ec::comb;
use crate::ec::point::Projective;

/// The curve P-256.
#[derive(Clone, Copy, Debug)]
pub(crate) struct P256;

/// `p = 2^256 - 2^224 + 2^192 + 2^96 - 1`.
pub(crate) const P: [u64; 4] = [
    0xffffffffffffffff,
    0x00000000ffffffff,
    0x0000000000000000,
    0xffffffff00000001,
];

/// The order of the generator.
pub(crate) const N: [u64; 4] = [
    0xf3b9cac2fc632551,
    0xbce6faada7179e84,
    0xffffffffffffffff,
    0xffffffff00000000,
];

impl Curve<4> for P256 {
    const FIELD: Mont<4> = Mont::new(P);
    const ORDER: Mont<4> = Mont::new(N);
    // b = 5ac635d8 aa3a93e7 b3ebbd55 769886bc 651d06b0 cc53b0f6 3bce3c3e 27d2604b,
    // Gx = 6b17d1f2 e12c4247 f8bce6e5 63a440f2 77037d81 2deb33a0 f4a13945 d898c296,
    // Gy = 4fe342e2 fe1a7f9b 8ee7eb4a 7c0f9e16 2bce3357 6b315ece cbb64068 37bf51f5,
    // each times 2^256 mod p (a test converts the plain values to check)
    const B: [u64; 4] = [
        0xd89cdf6229c4bddf,
        0xacf005cd78843090,
        0xe5a220abf7212ed6,
        0xdc30061d04874834,
    ];
    const GX: [u64; 4] = [
        0x79e730d418a9143c,
        0x75ba95fc5fedb601,
        0x79fb732b77622510,
        0x18905f76a53755c6,
    ];
    const GY: [u64; 4] = [
        0xddf25357ce95560a,
        0x8b4ab8e4ba19e45c,
        0xd2e88688dd21f325,
        0x8571ff1825885d85,
    ];

    fn field_inv(a: &[u64; 4]) -> [u64; 4] {
        super::inv::field_inv(&Self::FIELD, a)
    }

    fn order_inv(a: &[u64; 4]) -> [u64; 4] {
        super::inv::order_inv(&Self::ORDER, a)
    }

    fn mul_base(k: &[u64; 4]) -> Projective<Self, 4> {
        comb::mul_base::<Self, 4, TABLES, ROUNDS>(&TABLE, k)
    }
}
