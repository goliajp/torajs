use super::params::{N, P256};
use super::table_data::{ROUNDS, TABLE};
use super::*;
use crate::ct::Choice;
use crate::ec::Curve;
use crate::ec::mul::{booth, scalar_mul, window};
use crate::rand::EntropySource;
use crate::testutil::TestRng;

/// Affine coordinates in Montgomery form, or `None` for infinity.
fn affine(p: &Point) -> Option<([u64; 4], [u64; 4])> {
    if P256::FIELD.is_zero(&p.z).reveal() {
        None
    } else {
        Some(p.to_affine())
    }
}

/// Bits `lo - 1 ..` of `k` one at a time.
fn naive_window<const L: usize>(k: &[u64; L], lo: usize, width: usize) -> u64 {
    let mut v = 0;
    for j in 0..width {
        let b = lo + j;
        if b == 0 || b > 64 * L {
            continue;
        }
        v |= ((k[(b - 1) / 64] >> ((b - 1) % 64)) & 1) << j;
    }
    v
}

fn random<const L: usize>(rng: &mut TestRng) -> [u64; L] {
    let mut k = [0u64; L];
    for w in &mut k {
        let mut b = [0u8; 8];
        rng.fill(&mut b).unwrap();
        *w = u64::from_le_bytes(b);
    }
    k
}

#[test]
fn window_reads_the_shifted_bits() {
    let mut rng = TestRng(1);
    for _ in 0..20 {
        let k4 = random::<4>(&mut rng);
        let k6 = random::<6>(&mut rng);
        for width in [6, 7] {
            for lo in 0..=64 * 6 + 1 {
                if lo <= 64 * 4 + 1 {
                    assert_eq!(window(&k4, lo, width), naive_window(&k4, lo, width));
                }
                assert_eq!(window(&k6, lo, width), naive_window(&k6, lo, width));
            }
        }
    }
}

#[test]
fn booth_digits_sum_to_the_window() {
    // a W + 1-bit window w stands for bits w >> 1 plus the carry in w & 1;
    // the digit d satisfies d = (w >> 1) + (w & 1) - 2^W [high bit]
    for w in 0..64u64 {
        let (d, neg) = booth::<5>(w);
        let want = (w >> 1) as i64 + (w & 1) as i64 - if w >> 5 == 1 { 32 } else { 0 };
        let got = if neg.reveal() { -(d as i64) } else { d as i64 };
        assert_eq!(got, want, "w = {w}");
    }
    for w in 0..128u64 {
        let (d, neg) = booth::<6>(w);
        let want = (w >> 1) as i64 + (w & 1) as i64 - if w >> 6 == 1 { 64 } else { 0 };
        let got = if neg.reveal() { -(d as i64) } else { d as i64 };
        assert_eq!(got, want, "w = {w}");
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
fn add_affine_matches_add() {
    let g = Point::GENERATOR;
    let o = Point::IDENTITY;
    let (gx, gy) = g.to_affine();
    let three_g = g.double().add(&g);
    let (tx, ty) = three_g.to_affine();
    // infinity, doubling, inverse and a generic sum
    assert_eq!(affine(&o.add_affine(&gx, &gy)), affine(&g));
    assert_eq!(affine(&g.add_affine(&gx, &gy)), affine(&g.double()));
    let minus_g = g.neg(Choice::TRUE);
    assert_eq!(affine(&minus_g.add_affine(&gx, &gy)), None);
    assert_eq!(affine(&g.add_affine(&tx, &ty)), affine(&g.add(&three_g)));
    // a projective operand with Z != 1
    let p = g.double().double();
    assert_eq!(affine(&p.add_affine(&tx, &ty)), affine(&p.add(&three_g)));
}

#[test]
fn mul_base_matches_scalar_mul() {
    let g = Point::GENERATOR;
    let mut nm1 = N;
    nm1[0] -= 1;
    let mut np1 = N;
    np1[0] += 1;
    let mut cases = std::vec![
        [0u64; 4],
        [1, 0, 0, 0],
        [2, 0, 0, 0],
        [32, 0, 0, 0],
        [33, 0, 0, 0],
        nm1,
        N,
        np1,
        [u64::MAX; 4],
        [0x5555_5555_5555_5555; 4],
        [0xaaaa_aaaa_aaaa_aaaa; 4],
        // every 6-bit window 100000: digit -32 with a carry each time
        [
            0x8208_2082_0820_8208,
            0x2082_0820_8208_2082,
            0x0820_8208_2082_0820,
            0x8208_2082_0820_8208
        ],
    ];
    let mut rng = TestRng(9);
    for _ in 0..64 {
        cases.push(random::<4>(&mut rng));
    }
    for k in &cases {
        assert_eq!(
            affine(&P256::mul_base(k)),
            affine(&scalar_mul(&g, k)),
            "k = {k:x?}"
        );
    }
    // [n]G and [0]G are infinity; [n - 1]G = -G
    assert_eq!(affine(&P256::mul_base(&N)), None);
    assert_eq!(affine(&P256::mul_base(&[0; 4])), None);
    assert_eq!(affine(&P256::mul_base(&nm1)), affine(&g.neg(Choice::TRUE)));
}
