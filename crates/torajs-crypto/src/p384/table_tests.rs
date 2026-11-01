use super::params::{N, P384};
use super::table_data::{ROUNDS, TABLE};
use super::*;
use crate::ct::Choice;
use crate::ec::Curve;
use crate::ec::mul::scalar_mul;
use crate::rand::EntropySource;
use crate::testutil::TestRng;

/// Affine coordinates in Montgomery form, or `None` for infinity.
fn affine(p: &Point) -> Option<([u64; 6], [u64; 6])> {
    if P384::FIELD.is_zero(&p.z).reveal() {
        None
    } else {
        Some(p.to_affine())
    }
}

#[test]
fn table_holds_the_generator_multiples() {
    let mut base = Point::GENERATOR;
    for table in &TABLE {
        let mut p = base;
        for [x, y] in table {
            assert_eq!(affine(&p), Some((*x, *y)));
            assert!(Point::on_curve(x, y).reveal());
            p = p.add(&base);
        }
        for _ in 0..6 * ROUNDS {
            base = base.double();
        }
    }
}

#[test]
fn mul_base_matches_scalar_mul() {
    let g = Point::GENERATOR;
    let mut nm1 = N;
    nm1[0] -= 1;
    let mut np1 = N;
    np1[0] += 1;
    let mut cases = std::vec![
        [0u64; 6],
        [1, 0, 0, 0, 0, 0],
        [2, 0, 0, 0, 0, 0],
        [32, 0, 0, 0, 0, 0],
        [33, 0, 0, 0, 0, 0],
        nm1,
        N,
        np1,
        [u64::MAX; 6],
        [0x5555_5555_5555_5555; 6],
        [0xaaaa_aaaa_aaaa_aaaa; 6],
        // every 6-bit window 100000: digit -32 with a carry each time
        [
            0x8208_2082_0820_8208,
            0x2082_0820_8208_2082,
            0x0820_8208_2082_0820,
            0x8208_2082_0820_8208,
            0x2082_0820_8208_2082,
            0x0820_8208_2082_0820
        ],
    ];
    let mut rng = TestRng(11);
    for _ in 0..64 {
        let mut k = [0u64; 6];
        for w in &mut k {
            let mut b = [0u8; 8];
            rng.fill(&mut b).unwrap();
            *w = u64::from_le_bytes(b);
        }
        cases.push(k);
    }
    for k in &cases {
        assert_eq!(
            affine(&P384::mul_base(k)),
            affine(&scalar_mul(&g, k)),
            "k = {k:x?}"
        );
    }
    // [n]G and [0]G are infinity; [n - 1]G = -G
    assert_eq!(affine(&P384::mul_base(&N)), None);
    assert_eq!(affine(&P384::mul_base(&[0; 6])), None);
    assert_eq!(affine(&P384::mul_base(&nm1)), affine(&g.neg(Choice::TRUE)));
}
