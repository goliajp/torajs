//! The P-384 domain parameters (FIPS 186-5 / SP 800-186 §3.2.1.4,
//! secp384r1), as little-endian 64-bit limbs.
#![forbid(unsafe_code)]

use super::table_data::{ROUNDS, TABLE, TABLES};
use crate::bn::Mont;
use crate::ec::Curve;
use crate::ec::comb;
use crate::ec::point::Projective;

/// The curve P-384.
#[derive(Clone, Copy, Debug)]
pub(crate) struct P384;

/// `p = 2^384 - 2^128 - 2^96 + 2^32 - 1`.
pub(crate) const P: [u64; 6] = [
    0x00000000ffffffff,
    0xffffffff00000000,
    0xfffffffffffffffe,
    0xffffffffffffffff,
    0xffffffffffffffff,
    0xffffffffffffffff,
];

/// The order of the generator.
pub(crate) const N: [u64; 6] = [
    0xecec196accc52973,
    0x581a0db248b0a77a,
    0xc7634d81f4372ddf,
    0xffffffffffffffff,
    0xffffffffffffffff,
    0xffffffffffffffff,
];

impl Curve<6> for P384 {
    const FIELD: Mont<6> = Mont::new(P);
    const ORDER: Mont<6> = Mont::new(N);
    // b = b3312fa7 e23ee7e4 988e056b e3f82d19 181d9c6e fe814112 0314088f
    //     5013875a c656398d 8a2ed19d 2a85c8ed d3ec2aef,
    // Gx = aa87ca22 be8b0537 8eb1c71e f320ad74 6e1d3b62 8ba79b98 59f741e0
    //      82542a38 5502f25d bf55296c 3a545e38 72760ab7,
    // Gy = 3617de4a 96262c6f 5d9e98bf 9292dc29 f8f41dbd 289a147c e9da3113
    //      b5f0b8c0 0a60b1ce 1d7e819d 7a431d7c 90ea0e5f,
    // each times 2^384 mod p (a test converts the plain values to check)
    const B: [u64; 6] = [
        0x081188719d412dcc,
        0xf729add87a4c32ec,
        0x77f2209b1920022e,
        0xe3374bee94938ae2,
        0xb62b21f41f022094,
        0xcd08114b604fbff9,
    ];
    const GX: [u64; 6] = [
        0x3dd0756649c0b528,
        0x20e378e2a0d6ce38,
        0x879c3afc541b4d6e,
        0x6454868459a30eff,
        0x812ff723614ede2b,
        0x4d3aadc2299e1513,
    ];
    const GY: [u64; 6] = [
        0x23043dad4b03a4fe,
        0xa1bfa8bf7bb4a9ac,
        0x8bade7562e83b050,
        0xc6c3521968f4ffd9,
        0xdd8002263969a840,
        0x2b78abc25a15c5e9,
    ];

    fn field_inv(a: &[u64; 6]) -> [u64; 6] {
        super::inv::field_inv(&Self::FIELD, a)
    }

    fn order_inv(a: &[u64; 6]) -> [u64; 6] {
        super::inv::order_inv(&Self::ORDER, a)
    }

    fn mul_base(k: &[u64; 6]) -> Projective<Self, 6> {
        comb::mul_base::<Self, 6, TABLES, ROUNDS>(&TABLE, k)
    }
}
