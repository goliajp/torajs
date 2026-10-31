use super::params::{N, P};
use super::*;
use crate::ct::Choice;
use crate::ec::mul::scalar_mul;
use crate::testutil::{hex, unhex};
use std::format;
use std::string::String;
use std::vec::Vec;

/// Affine coordinates as big-endian hex, or `None` for infinity.
fn affine(p: &Point) -> Option<(String, String)> {
    let f = &P256::FIELD;
    if f.is_zero(&p.z).reveal() {
        return None;
    }
    let (x, y) = p.to_affine();
    let mut out = [0u8; ELEMENT_LEN];
    f.encode_be(&f.leave_mont(&x), &mut out);
    let xs = hex(&out);
    f.encode_be(&f.leave_mont(&y), &mut out);
    Some((xs, hex(&out)))
}

fn scalar(s: &str) -> [u64; 4] {
    let (k, _) = P256::ORDER.decode_be(&unhex(s));
    k
}

fn mont(s: &str) -> [u64; 4] {
    let (v, ok) = P256::FIELD.decode_be(&unhex(s));
    assert!(ok.reveal());
    P256::FIELD.enter_mont(&v)
}

const GX: &str = "6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296";
const GY: &str = "4fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5";

#[test]
fn montgomery_constants_match_the_plain_values() {
    assert_eq!(P256::GX, mont(GX));
    assert_eq!(P256::GY, mont(GY));
    let b = "5ac635d8aa3a93e7b3ebbd55769886bc651d06b0cc53b0f63bce3c3e27d2604b";
    assert_eq!(P256::B, mont(b));
    // (p - 2) and (p + 1) / 4, computed with Python integers
    let p2 = [
        0xfffffffffffffffd,
        0x00000000ffffffff,
        0x0000000000000000,
        0xffffffff00000001,
    ];
    let q = [0, 0x40000000, 0x4000000000000000, 0x3fffffffc0000000];
    assert_eq!(<P256 as Curve<4>>::INV_EXP, p2);
    assert_eq!(<P256 as Curve<4>>::SQRT_EXP, q);
    assert_eq!(P256::FIELD.modulus, P);
    assert_eq!(P256::ORDER.modulus, N);
    assert!(Point::on_curve(&P256::GX, &P256::GY).reveal());
}

#[test]
fn multiples_of_the_generator() {
    let g = Point::GENERATOR;
    // [k]G for k = 1, 2, 3, n - 1 and a 256-bit k; the first three are the
    // NIST point-multiplication vectors, the rest computed with Python
    let cases = [
        ("01", GX, GY),
        (
            "02",
            "7cf27b188d034f7e8a52380304b51ac3c08969e277f21b35a60b48fc47669978",
            "07775510db8ed040293d9ac69f7430dbba7dade63ce982299e04b79d227873d1",
        ),
        (
            "03",
            "5ecbe4d1a6330a44c8f7ef951d4bf165e6c6b721efada985fb41661bc6e7fd6c",
            "8734640c4998ff7e374b06ce1a64a2ecd82ab036384fb83d9a79b127a27d5032",
        ),
        (
            "ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632550",
            GX,
            "b01cbd1c01e58065711814b583f061e9d431cca994cea1313449bf97c840ae0a",
        ),
        (
            "0123456789abcdeffedcba98765432100123456789abcdeffedcba9876543210",
            "db2f02688f1616084d652c2d0161003f1feeca7c285464d2e3e3a83c5d24019b",
            "746cc74d733f9e8eaff46fb01be6ce86a492a7140f06573da460481e88044b24",
        ),
    ];
    for (k, x, y) in cases {
        let k = format!("{k:0>64}");
        let got = affine(&scalar_mul(&g, &scalar(&k)));
        assert_eq!(got, Some((x.into(), y.into())), "k = {k}");
    }
    // [n]G = O and [0]G = O
    assert_eq!(affine(&scalar_mul(&g, &N)), None);
    assert_eq!(affine(&scalar_mul(&g, &[0; 4])), None);
}

#[test]
fn complete_formulas_on_special_inputs() {
    let g = Point::GENERATOR;
    let o = Point::IDENTITY;
    let two_g = affine(&g.double());
    assert_eq!(affine(&g.add(&g)), two_g);
    assert_eq!(affine(&g.add(&o)), affine(&g));
    assert_eq!(affine(&o.add(&g)), affine(&g));
    assert_eq!(affine(&o.add(&o)), None);
    assert_eq!(affine(&o.double()), None);
    assert_eq!(affine(&g.add(&g.neg(Choice::TRUE))), None);
    assert_eq!(affine(&g.neg(Choice::FALSE)), affine(&g));
    // [n - 1]G = -G
    let mut nm1 = N;
    nm1[0] -= 1;
    assert_eq!(affine(&scalar_mul(&g, &nm1)), affine(&g.neg(Choice::TRUE)));
    let sel = Point::select(Choice::TRUE, &o, &g);
    assert_eq!(affine(&sel), None);
}

fn compress(uncompressed: &[u8]) -> Vec<u8> {
    let mut c = Vec::from(&uncompressed[..33]);
    c[0] = 0x02 | (uncompressed[64] & 1);
    c
}

#[test]
fn sec1_round_trips() {
    let (mut odd_seen, mut even_seen) = (false, false);
    for k in [1u8, 2, 3, 5, 6] {
        for negate in [false, true] {
            let mut b = [0u8; 32];
            b[31] = k;
            let mut key = SecretKey::from_bytes(&b).unwrap();
            if negate {
                let mut d = N;
                d[0] -= u64::from(k);
                key = SecretKey { d };
            }
            let public = key.public_key();
            let u = public.to_sec1_uncompressed();
            odd_seen |= u[64] & 1 == 1;
            even_seen |= u[64] & 1 == 0;
            assert_eq!(PublicKey::from_sec1(&u), Ok(public));
            assert_eq!(PublicKey::from_sec1(&compress(&u)), Ok(public), "k {k}");
        }
    }
    assert!(odd_seen && even_seen);
}

#[test]
fn sec1_rejects_bad_encodings() {
    let g = SecretKey::from_bytes(&{
        let mut b = [0u8; 32];
        b[31] = 1;
        b
    })
    .unwrap()
    .public_key()
    .to_sec1_uncompressed();
    assert_eq!(hex(&g[1..33]), GX);
    let bad = |bytes: &[u8]| assert_eq!(PublicKey::from_sec1(bytes), Err(InvalidPublicKey));
    bad(&[]);
    bad(&[0x00]);
    bad(&g[..64]);
    bad(&[&g[..], &[0][..]].concat());
    bad(&compress(&g)[..32]);
    for tag in [0x00, 0x01, 0x05, 0x06, 0x07] {
        let mut v = g;
        v[0] = tag;
        bad(&v);
    }
    // off the curve
    let mut v = g;
    v[64] ^= 1;
    bad(&v);
    // x = 0 is on the curve, so x = p would decode if it were reduced
    let p = unhex("ffffffff00000001000000000000000000000000ffffffffffffffffffffffff");
    let zero_x = [&[0x02][..], &[0u8; 32]].concat();
    let on = PublicKey::from_sec1(&zero_x)
        .unwrap()
        .to_sec1_uncompressed();
    assert_eq!(
        hex(&on[33..]),
        "66485c780e2f83d72433bd5d84a06bb6541c2af31dae871728bf856a174f93f4"
    );
    bad(&[&[0x02][..], &p].concat());
    bad(&[&[0x04][..], &p, &on[33..]].concat());
    // y = p
    bad(&[&g[..33], &p[..]].concat());
    // x = 1 has no point on the curve (x^3 - 3x + b is not a square)
    let mut one = [0u8; 33];
    one[0] = 0x02;
    one[32] = 1;
    bad(&one);
    one[0] = 0x03;
    bad(&one);
}

#[test]
fn secret_key_range() {
    let mut n = [0u8; 32];
    P256::ORDER.encode_be(&N, &mut n);
    assert_eq!(SecretKey::from_bytes(&n).unwrap_err(), InvalidSecretKey);
    assert!(SecretKey::from_bytes(&[0; 32]).is_err());
    assert!(SecretKey::from_bytes(&[0xff; 32]).is_err());
    let mut nm1 = n;
    nm1[31] -= 1;
    assert_eq!(SecretKey::from_bytes(&nm1).unwrap().to_bytes(), nm1);
}

/// Hands out `script` first, then counts upwards; fails when `fail`.
struct Scripted<'a> {
    script: &'a [u8],
    next: u8,
    fail: bool,
}

impl EntropySource for Scripted<'_> {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        if self.fail {
            return Err(EntropyError);
        }
        for b in buf {
            if let Some((&first, rest)) = self.script.split_first() {
                *b = first;
                self.script = rest;
            } else {
                self.next = self.next.wrapping_add(1);
                *b = self.next;
            }
        }
        Ok(())
    }
}

#[test]
fn generate_rejects_out_of_range_draws() {
    // two rejected draws (n or more, then zero) before an accepted one
    let mut script = [0xffu8; 64];
    script[32..].fill(0);
    let mut rng = Scripted {
        script: &script,
        next: 0,
        fail: false,
    };
    let key = SecretKey::generate(&mut rng).unwrap();
    let want: Vec<u8> = (1..=32).collect();
    assert_eq!(key.to_bytes()[..], want[..]);
    let mut broken = Scripted {
        script: &[],
        next: 0,
        fail: true,
    };
    assert_eq!(SecretKey::generate(&mut broken).unwrap_err(), EntropyError);
}

#[test]
fn agreement_is_symmetric_and_debug_hides_secrets() {
    let mut rng = Scripted {
        script: &[],
        next: 7,
        fail: false,
    };
    let a = SecretKey::generate(&mut rng).unwrap();
    let b = SecretKey::generate(&mut rng).unwrap();
    let ka = a.agree(&b.public_key());
    let kb = b.agree(&a.public_key());
    assert_eq!(ka.as_bytes(), kb.as_bytes());
    assert_eq!(format!("{a:?}"), "SecretKey");
    assert_eq!(format!("{ka:?}"), "SharedSecret");
    let pk = format!("{:?}", a.public_key());
    assert_eq!(
        pk,
        format!("PublicKey({})", hex(&a.public_key().to_sec1_uncompressed()))
    );
    assert_eq!(format!("{InvalidPublicKey}"), "invalid P-256 public key");
    assert_eq!(format!("{InvalidSecretKey}"), "invalid P-256 private key");
}
