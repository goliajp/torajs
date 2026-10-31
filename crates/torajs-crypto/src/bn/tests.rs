use super::Mont;
use super::reference::{check_mul, minus, random_against_reference};
use crate::ct::Choice;
use crate::testutil::{hex, unhex};

const M61: Mont<1> = Mont::new([(1 << 61) - 1]);
const P256_P: Mont<4> = Mont::new([
    0xffffffffffffffff,
    0x00000000ffffffff,
    0x0000000000000000,
    0xffffffff00000001,
]);
const P256_N: Mont<4> = Mont::new([
    0xf3b9cac2fc632551,
    0xbce6faada7179e84,
    0xffffffffffffffff,
    0xffffffff00000000,
]);
const P384_P: Mont<6> = Mont::new([
    0x00000000ffffffff,
    0xffffffff00000000,
    0xfffffffffffffffe,
    0xffffffffffffffff,
    0xffffffffffffffff,
    0xffffffffffffffff,
]);

/// Values computed with Python's integers (`pow`, `%`), independently of
/// the code under test.
struct Vectors<const N: usize> {
    m0inv: u64,
    one: [u64; N],
    r2: [u64; N],
    a: [u64; N],
    b: [u64; N],
    /// a b R^-1 mod p
    mul: [u64; N],
    add: [u64; N],
    sub: [u64; N],
    /// a^(p-2) mod p
    inv: [u64; N],
}

const A4: [u64; 4] = [
    0xf4a13945d898c296,
    0x77037d812deb33a0,
    0xf8bce6e563a440f2,
    0x6b17d1f2e12c4247,
];
const B4: [u64; 4] = [
    0xcbb6406837bf51f5,
    0x2bce33576b315ece,
    0x8ee7eb4a7c0f9e16,
    0x4fe342e2fe1a7f9b,
];
const ADD4: [u64; 4] = [
    0xc05779ae1058148b,
    0xa2d1b0d8991c926f,
    0x87a4d22fdfb3df08,
    0xbafb14d5df46c1e3,
];
const SUB4: [u64; 4] = [
    0x28eaf8dda0d970a1,
    0x4b354a29c2b9d4d2,
    0x69d4fb9ae794a2dc,
    0x1b348f0fe311c2ac,
];

fn check_vectors<const N: usize>(m: &Mont<N>, v: &Vectors<N>) {
    assert_eq!(m.m0inv, v.m0inv);
    assert_eq!(m.one, v.one);
    assert_eq!(m.r2, v.r2);
    assert_eq!(m.mul(&v.a, &v.b), v.mul);
    assert_eq!(m.sq(&v.a), m.mul(&v.a, &v.a));
    assert_eq!(m.add(&v.a, &v.b), v.add);
    assert_eq!(m.sub(&v.a, &v.b), v.sub);
    // p - 2 as the exponent, then back out of Montgomery form
    let mut e = m.modulus;
    e[0] -= 2;
    let am = m.enter_mont(&v.a);
    let inv = m.pow_const(&am, &e);
    assert_eq!(m.leave_mont(&inv), v.inv);
    assert_eq!(m.mul(&inv, &am), m.one);
    assert_eq!(m.leave_mont(&am), v.a);
}

#[test]
fn fixed_vectors() {
    check_vectors(
        &M61,
        &Vectors {
            m0inv: 0x2000000000000001,
            one: [8],
            r2: [0x40],
            a: [0x0b9ac46a898732de],
            b: [0x0aa873beca310a12],
            mul: [0x1ca6bd10d70d0b93],
            add: [0x1643382953b83cf0],
            sub: [0x00f250abbf5628cc],
            inv: [0x14da1638c6946f46],
        },
    );
    check_vectors(
        &P256_P,
        &Vectors {
            m0inv: 1,
            one: [
                0x0000000000000001,
                0xffffffff00000000,
                0xffffffffffffffff,
                0x00000000fffffffe,
            ],
            r2: [
                0x0000000000000003,
                0xfffffffbffffffff,
                0xfffffffffffffffe,
                0x00000004fffffffd,
            ],
            a: A4,
            b: B4,
            mul: [
                0x31bac195c45209ac,
                0x7dfafdb3096cda3d,
                0x8bd273e2834c5e4a,
                0xc6d07b446e2462a5,
            ],
            add: ADD4,
            sub: SUB4,
            inv: [
                0x664c49e577f35238,
                0x707d656273744b65,
                0x24936933b69b16ab,
                0xe060cbb088706d5d,
            ],
        },
    );
    check_vectors(
        &P256_N,
        &Vectors {
            m0inv: 0xccd1c8aaee00bc4f,
            one: [
                0x0c46353d039cdaaf,
                0x4319055258e8617b,
                0x0000000000000000,
                0x00000000ffffffff,
            ],
            r2: [
                0x83244c95be79eea2,
                0x4699799c49bd6fa6,
                0x2845b2392b6bec59,
                0x66e12d94f3d95620,
            ],
            a: A4,
            b: B4,
            mul: [
                0x9bb7aaddf2508da1,
                0xec817f5fc265eeb4,
                0xf9df5ea0001471dd,
                0x2c0541c930806259,
            ],
            add: ADD4,
            sub: SUB4,
            inv: [
                0x8caaa102e7efdd93,
                0x0df0052a93d05ca4,
                0xb57084bceeab1548,
                0x4a8dbb62c2548ddc,
            ],
        },
    );
}

fn wraparound<const N: usize>(m: &Mont<N>) {
    let (zero, pm1) = ([0u64; N], minus(m, 1));
    let (mut one, mut two) = ([0u64; N], [0u64; N]);
    one[0] = 1;
    two[0] = 2;
    assert_eq!(m.add(&pm1, &one), zero);
    assert_eq!(m.add(&pm1, &pm1), minus(m, 2));
    assert_eq!(m.sub(&zero, &one), pm1);
    assert_eq!(m.sub(&one, &two), pm1);
    assert_eq!(m.sub(&pm1, &pm1), zero);
    // plain p - 1 times itself, and p - 1 with 0, against the reference
    check_mul(m, &pm1, &pm1, "(p - 1)^2");
    check_mul(m, &pm1, &zero, "(p - 1) 0");
    // (-1)(-1) = 1, in Montgomery form
    let pm1m = m.enter_mont(&pm1);
    assert_eq!(m.mul(&pm1m, &pm1m), m.one);
    assert_eq!(m.mul(&pm1m, &zero), zero);
}

#[test]
fn add_sub_wrap_around() {
    wraparound(&M61);
    wraparound(&P256_P);
    wraparound(&P256_N);
    wraparound(&P384_P);
}

#[test]
fn bytes_round_trip_and_range_check() {
    let m = &P256_P;
    let a_be = unhex("6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296");
    let (a, ok) = m.decode_be(&a_be);
    assert!(ok.reveal());
    assert_eq!(a, A4);
    let mut out = [0u8; 32];
    m.encode_be(&a, &mut out);
    assert_eq!(out[..], a_be[..]);

    let p_be = unhex("ffffffff00000001000000000000000000000000ffffffffffffffffffffffff");
    let (v, ok) = m.decode_be(&p_be);
    assert!(!ok.reveal());
    assert_eq!(v, [0; 4]);
    let (_, ok) = m.decode_be(&[0xff; 32]);
    assert!(!ok.reveal());
    let mut pm1 = p_be.clone();
    pm1[31] -= 1;
    let (v, ok) = m.decode_be(&pm1);
    assert!(ok.reveal());
    m.encode_be(&v, &mut out);
    assert_eq!(hex(&out), hex(&pm1));
    assert!(m.decode_be(&[0; 32]).1.reveal());

    let (v, ok) = M61.decode_be(&unhex("1fffffffffffffff"));
    assert!(!ok.reveal() && v == [0]);
    assert!(M61.decode_be(&unhex("1ffffffffffffffe")).1.reveal());
}

#[test]
fn select_eq_and_zero() {
    let m = &P256_N;
    assert_eq!(m.select(Choice::TRUE, &A4, &B4), A4);
    assert_eq!(m.select(Choice::FALSE, &A4, &B4), B4);
    assert!(m.ct_eq(&A4, &A4).reveal());
    assert!(!m.ct_eq(&A4, &B4).reveal());
    let mut c = A4;
    c[3] ^= 1 << 63;
    assert!(!m.ct_eq(&A4, &c).reveal());
    assert!(m.is_zero(&[0; 4]).reveal());
    assert!(!m.is_zero(&[0, 0, 0, 1]).reveal());
    assert!(!m.is_zero(&m.one).reveal());
}

#[test]
fn random_mul_add_sub_match_reference() {
    random_against_reference(&M61, 0x9e37_79b9_7f4a_7c15);
    random_against_reference(&P256_P, 0x0123_4567_89ab_cdef);
    random_against_reference(&P256_N, 0xdead_beef_cafe_f00d);
    random_against_reference(&P384_P, 0x5851_f42d_4c95_7f2d);
}
