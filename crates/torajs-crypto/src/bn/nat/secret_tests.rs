//! The secret-value arithmetic against the test-only reference
//! (schoolbook products, bit-by-bit reduction) on fixed-seed random
//! operands, for moduli of 1 to 64 limbs.

use super::super::super::reference::{XorShift, schoolbook, slow_mod};
use super::super::{MAX_LIMBS, Modulus, Nat};
use std::vec::Vec;

fn nat(limbs: &[u64]) -> Nat {
    let mut n = Nat::ZERO;
    n.limbs[..limbs.len()].copy_from_slice(limbs);
    n.len = limbs.len();
    n
}

fn random_limbs(rng: &mut XorShift, len: usize) -> Vec<u64> {
    (0..len).map(|_| rng.next()).collect()
}

/// An odd modulus of `len` limbs with a non-zero top limb.
fn random_modulus(rng: &mut XorShift, len: usize) -> Modulus {
    let mut m = random_limbs(rng, len);
    m[0] |= 1;
    m[len - 1] |= 1 << 63 >> (rng.next() % 62);
    Modulus::new(&nat(&m))
}

fn below(rng: &mut XorShift, m: &Modulus) -> Nat {
    let len = m.len();
    let mut x = nat(&slow_mod(&random_limbs(rng, len), &m.m.limbs[..len]));
    x.len = len;
    x
}

fn limbs(x: &Nat, len: usize) -> Vec<u64> {
    x.limbs[..len].to_vec()
}

/// `x^e mod m` by square and multiply over all the bits of `e`.
fn ref_pow(x: &[u64], e: &[u64], m: &[u64]) -> Vec<u64> {
    let mut acc = slow_mod(&[1], m);
    for i in (0..64 * e.len()).rev() {
        acc = slow_mod(&schoolbook(&acc, &acc), m);
        if (e[i / 64] >> (i % 64)) & 1 == 1 {
            acc = slow_mod(&schoolbook(&acc, x), m);
        }
    }
    acc
}

const LENGTHS: [usize; 7] = [1, 2, 3, 8, 17, 32, MAX_LIMBS];

#[test]
fn add_sub_mul_mod_match_reference() {
    let mut rng = XorShift(0x243f6a8885a308d3);
    for len in LENGTHS {
        let m = random_modulus(&mut rng, len);
        let p = &m.m.limbs[..len];
        for _ in 0..20 {
            let (a, b) = (below(&mut rng, &m), below(&mut rng, &m));
            let (av, bv) = (limbs(&a, len), limbs(&b, len));
            let mut sum = av.clone();
            sum.push(0);
            let mut c = 0u128;
            for (s, &y) in sum.iter_mut().zip(&bv) {
                let t = u128::from(*s) + u128::from(y) + c;
                *s = t as u64;
                c = t >> 64;
            }
            sum[len] = c as u64;
            assert_eq!(limbs(&m.add_mod(&a, &b), len), slow_mod(&sum, p));
            // (a - b) + b = a
            let d = m.sub_mod(&a, &b);
            assert_eq!(limbs(&m.add_mod(&d, &b), len), av);
            assert_eq!(
                limbs(&m.mul_mod(&a, &b), len),
                slow_mod(&schoolbook(&av, &bv), p)
            );
        }
    }
}

#[test]
fn reduce_matches_reference() {
    let mut rng = XorShift(0x13198a2e03707344);
    for len in LENGTHS {
        let m = random_modulus(&mut rng, len);
        for a_len in [0, 1, len, len + 1, 2 * len, MAX_LIMBS] {
            let a_len = a_len.min(MAX_LIMBS);
            let a = random_limbs(&mut rng, a_len);
            let r = m.reduce(&nat(&a));
            assert_eq!(r.len, len);
            let want = if a.is_empty() {
                std::vec![0; len]
            } else {
                slow_mod(&a, &m.m.limbs[..len])
            };
            assert_eq!(limbs(&r, len), want, "len {len}, a_len {a_len}");
        }
    }
}

#[test]
fn pow_secret_matches_reference() {
    let mut rng = XorShift(0xa4093822299f31d0);
    for len in [1, 2, 5, 9] {
        let m = random_modulus(&mut rng, len);
        let p = m.m.limbs[..len].to_vec();
        for e_len in [1, len] {
            let x = below(&mut rng, &m);
            let e = random_limbs(&mut rng, e_len);
            let got = m.pow_secret(&x, &nat(&e));
            assert_eq!(limbs(&got, len), ref_pow(&limbs(&x, len), &e, &p));
        }
        // zero exponent, and an exponent whose windows are all zero but one
        let x = below(&mut rng, &m);
        let one = slow_mod(&[1], &p);
        assert_eq!(limbs(&m.pow_secret(&x, &nat(&[0, 0])), len), one);
        let e = [0, 1 << 60];
        assert_eq!(
            limbs(&m.pow_secret(&x, &nat(&e)), len),
            ref_pow(&limbs(&x, len), &e, &p)
        );
    }
}

#[test]
fn pow_secret_agrees_with_pow_pub_on_large_moduli() {
    let mut rng = XorShift(0x082efa98ec4e6c89);
    for len in [32, MAX_LIMBS] {
        let m = random_modulus(&mut rng, len);
        let x = below(&mut rng, &m);
        let e = rng.next() | 1;
        // the exponent padded to many limbs gives the same value
        let mut padded = nat(&[e]);
        padded.len = len;
        assert_eq!(m.pow_secret(&x, &padded), m.pow_pub(&x, e));
    }
}

#[test]
fn inv_vartime_inverts_units_and_refuses_the_rest() {
    let mut rng = XorShift(0x452821e638d01377);
    for len in LENGTHS {
        let m = random_modulus(&mut rng, len);
        for _ in 0..5 {
            let a = below(&mut rng, &m);
            if let Some(inv) = m.inv_vartime(&a) {
                assert!(m.mul_mod(&a, &inv).ct_eq(&Nat::one(len)).reveal());
            }
        }
        assert!(m.inv_vartime(&Nat::one(len)).is_some());
        let mut zero = Nat::ZERO;
        zero.len = len;
        assert!(m.inv_vartime(&zero).is_none());
    }
    // 15 = 3 * 5: multiples of 3 or 5 have no inverse
    let m = Modulus::new(&nat(&[15]));
    for (a, inv) in [
        (1, Some(1)),
        (2, Some(8)),
        (3, None),
        (7, Some(13)),
        (10, None),
    ] {
        let got = m.inv_vartime(&nat(&[a])).map(|x| x.limbs[0]);
        assert_eq!(got, inv, "inverse of {a} mod 15");
    }
}

#[test]
fn mul_add_matches_reference_and_reports_overflow() {
    let mut rng = XorShift(0xbe5466cf34e90c6c);
    for (al, bl) in [(1, 1), (3, 7), (32, 32), (MAX_LIMBS, 1)] {
        let (a, b) = (random_limbs(&mut rng, al), random_limbs(&mut rng, bl));
        let c = random_limbs(&mut rng, 2);
        let mut want = schoolbook(&a, &b);
        let mut carry = 0u128;
        for (i, w) in want.iter_mut().enumerate() {
            let t = u128::from(*w) + u128::from(c.get(i).copied().unwrap_or(0)) + carry;
            *w = t as u64;
            carry = t >> 64;
        }
        let top = want.iter().rposition(|&w| w != 0).map_or(0, |i| i + 1);
        if top <= MAX_LIMBS {
            let got = Nat::mul_add(&nat(&a), &nat(&b), &nat(&c), top).unwrap();
            assert_eq!(limbs(&got, top), want[..top]);
        }
        if top > 0 && top - 1 <= MAX_LIMBS {
            assert!(Nat::mul_add(&nat(&a), &nat(&b), &nat(&c), top - 1).is_none());
        }
    }
}

#[test]
fn padded_decoding_and_comparisons() {
    let n = Nat::from_be_bytes_padded(&[0, 0, 1, 2], 3).unwrap();
    assert_eq!((n.len, n.limbs[0], n.limbs[1]), (3, 0x0102, 0));
    assert!(Nat::from_be_bytes_padded(&[1; 9], 1).is_none());
    assert!(Nat::from_be_bytes_padded(&[0; 100], 1).is_some());
    assert_eq!(Nat::from_be_bytes_padded(&[], 0).unwrap().len, 0);
    let (a, b) = (nat(&[5, 1]), nat(&[6]));
    assert!(!a.ct_lt(&b).reveal());
    assert!(b.ct_lt(&a).reveal());
    assert!(!a.ct_lt(&a).reveal());
    assert!(a.ct_eq(&nat(&[5, 1, 0])).reveal());
    assert!(nat(&[0, 0]).ct_is_zero().reveal());
    assert!(!b.ct_is_zero().reveal());
}
