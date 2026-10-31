use core::cmp::Ordering;

use super::super::Mont;
use super::super::reference::{XorShift, schoolbook, slow_mod};
use super::{MAX_LIMBS, Modulus, Nat};
use crate::testutil::unhex;
use std::vec;
use std::vec::Vec;

fn nat(limbs: &[u64]) -> Nat {
    let mut n = Nat::ZERO;
    n.limbs[..limbs.len()].copy_from_slice(limbs);
    n.len = limbs.len();
    n
}

#[test]
fn from_be_bytes_strips_leading_zeros() {
    let n = Nat::from_be_bytes(&[0, 0, 0, 1]).unwrap();
    assert_eq!((n.len, n.limbs[0], n.bits()), (1, 1, 1));
    let n = Nat::from_be_bytes(&unhex("000100000000000000ff")).unwrap();
    assert_eq!((n.len, n.limbs[0], n.limbs[1], n.bits()), (2, 0xff, 1, 65));
    let n = Nat::from_be_bytes(&unhex("8000000000000000")).unwrap();
    assert_eq!((n.len, n.bits()), (1, 64));
    for zero in [&[][..], &[0], &[0; 600]] {
        let n = Nat::from_be_bytes(zero).unwrap();
        assert_eq!((n.len, n.bits()), (0, 0));
        assert_eq!(n, Nat::ZERO);
    }
    // 512 bytes fit after a leading zero; 513 significant bytes do not
    let mut big = vec![0u8; 513];
    big[1] = 0x80;
    let n = Nat::from_be_bytes(&big).unwrap();
    assert_eq!((n.len, n.bits()), (MAX_LIMBS, 64 * MAX_LIMBS));
    big[0] = 1;
    assert!(Nat::from_be_bytes(&big).is_none());
}

#[test]
fn encode_be_pads_and_round_trips() {
    let bytes = unhex("0102030405060708090a0b");
    let n = Nat::from_be_bytes(&bytes).unwrap();
    let mut out = [0xaau8; 14];
    n.encode_be(&mut out);
    assert_eq!(out[..3], [0, 0, 0]);
    assert_eq!(out[3..], bytes[..]);
    let mut exact = [0u8; 11];
    n.encode_be(&mut exact);
    assert_eq!(exact[..], bytes[..]);
    let mut wide = [0xaau8; 8 * MAX_LIMBS + 3];
    n.encode_be(&mut wide);
    assert!(wide[..wide.len() - 11].iter().all(|&b| b == 0));
    let mut empty = [];
    Nat::ZERO.encode_be(&mut empty);
}

#[test]
#[should_panic(expected = "does not fit")]
fn encode_be_rejects_a_short_buffer() {
    let n = Nat::from_be_bytes(&unhex("010203")).unwrap();
    n.encode_be(&mut [0u8; 2]);
}

#[test]
fn cmp_ignores_length() {
    let a = nat(&[5, 0, 0]);
    let b = nat(&[5]);
    assert_eq!(a.cmp_value(&b), Ordering::Equal);
    assert_eq!(nat(&[0, 1]).cmp_value(&nat(&[u64::MAX])), Ordering::Greater);
    assert_eq!(nat(&[u64::MAX]).cmp_value(&nat(&[0, 1, 0])), Ordering::Less);
    assert_eq!(nat(&[1, 2]).cmp_value(&nat(&[2, 1])), Ordering::Greater);
    assert_eq!(Nat::ZERO.cmp_value(&nat(&[0, 0])), Ordering::Equal);
    assert_eq!(Nat::ZERO.cmp_value(&nat(&[1])), Ordering::Less);
}

#[test]
#[should_panic(expected = "modulus must be odd")]
fn modulus_rejects_even() {
    Modulus::new(&nat(&[4, 1]));
}

#[test]
#[should_panic(expected = "modulus must be odd")]
fn modulus_rejects_one() {
    Modulus::new(&nat(&[1]));
}

#[test]
fn agrees_with_the_fixed_width_kernel() {
    let p = [
        0xffffffffffffffff,
        0x00000000ffffffff,
        0x0000000000000000,
        0xffffffff00000001,
    ];
    let mont = Mont::new(p);
    let m = Modulus::new(&nat(&p));
    assert_eq!(m.modulus(), &nat(&p));
    assert_eq!(m.m0inv, mont.m0inv);
    assert_eq!(m.rr, nat(&mont.r2));
    let a = [1, 2, 3, 4];
    let b = [u64::MAX, 7, 0, 0xffffffff00000000];
    assert_eq!(m.mont_mul(&nat(&a), &nat(&b)), nat(&mont.mul(&a, &b)));
}

/// A random odd modulus of `len` limbs whose top limb is nonzero; every
/// fourth one has all-ones words to reach the carry extremes.
fn random_modulus(rng: &mut XorShift, len: usize, k: usize) -> Vec<u64> {
    let mut m: Vec<u64> = (0..len).map(|_| rng.next()).collect();
    if k % 4 == 3 {
        m.iter_mut().for_each(|w| *w = u64::MAX);
    }
    // vary the top limb's bit length from 64 down to 2
    let shift = rng.next() % 63;
    m[len - 1] = (m[len - 1] >> shift) | 1 << (63 - shift);
    m[0] |= 1;
    m
}

fn below(rng: &mut XorShift, m: &[u64], top: bool) -> Vec<u64> {
    if top {
        // m - 1 - small
        let mut v = m.to_vec();
        let mut k = 1 + rng.next() % 4;
        for w in v.iter_mut() {
            let (d, b) = w.overflowing_sub(k);
            *w = d;
            k = u64::from(b);
        }
        return v;
    }
    let w: Vec<u64> = (0..m.len()).map(|_| rng.next()).collect();
    slow_mod(&w, m)
}

/// `a b mod m` through the reference.
fn mul_mod(a: &[u64], b: &[u64], m: &[u64]) -> Vec<u64> {
    slow_mod(&schoolbook(a, b), m)
}

#[test]
fn random_moduli_match_reference() {
    let mut rng = XorShift(0x2545_f491_4f6c_dd1d);
    let lens = [1, 2, 3, 4, 5, 7, 16, 17, 32, 33, 48, 63, 64];
    for (k, &len) in lens.iter().cycle().take(3 * lens.len()).enumerate() {
        let mv = random_modulus(&mut rng, len, k);
        let m = Modulus::new(&nat(&mv));
        assert_eq!(mv[0].wrapping_mul(m.m0inv), u64::MAX, "m0inv, len {len}");
        let mut r2 = vec![0u64; 2 * len];
        r2.push(1);
        assert_eq!(m.rr, nat(&slow_mod(&r2, &mv)), "R^2, len {len}");
        for j in 0..8 {
            let a = below(&mut rng, &mv, j % 4 == 1 || j % 4 == 3);
            let b = below(&mut rng, &mv, j % 4 >= 2);
            let prod = m.mont_mul(&nat(&a), &nat(&b));
            assert_eq!(prod.cmp_value(&m.m), Ordering::Less, "reduced, len {len}");
            let mut shifted = vec![0u64; len];
            shifted.extend_from_slice(&prod.limbs[..len]);
            assert_eq!(
                slow_mod(&shifted, &mv),
                mul_mod(&a, &b, &mv),
                "mont_mul, len {len} case {j}"
            );
        }
    }
}

#[test]
fn pow_pub_matches_reference() {
    let mut rng = XorShift(0x9e37_79b9_7f4a_7c15);
    for (k, len) in [1, 2, 5, 16, 32, 64].into_iter().enumerate() {
        let mv = random_modulus(&mut rng, len, k);
        let m = Modulus::new(&nat(&mv));
        let x = below(&mut rng, &mv, k % 2 == 1);
        for e in [1, 2, 3, 17, 65537, rng.next() | 1 << 63] {
            let mut want = vec![0u64; len];
            want[0] = 1;
            let want = (0..64).rev().fold(want, |acc, bit| {
                let acc = mul_mod(&acc, &acc, &mv);
                if (e >> bit) & 1 == 1 {
                    mul_mod(&acc, &x, &mv)
                } else {
                    acc
                }
            });
            assert_eq!(m.pow_pub(&nat(&x), e), nat(&want), "len {len} e {e}");
        }
    }
}
