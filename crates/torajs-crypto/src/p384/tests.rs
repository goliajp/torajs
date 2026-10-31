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
    let f = &P384::FIELD;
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

fn scalar(s: &str) -> [u64; 6] {
    let (k, _) = P384::ORDER.decode_be(&unhex(s));
    k
}

fn mont(s: &str) -> [u64; 6] {
    let (v, ok) = P384::FIELD.decode_be(&unhex(s));
    assert!(ok.reveal());
    P384::FIELD.enter_mont(&v)
}

fn key(k: u8) -> SecretKey {
    let mut b = [0u8; ELEMENT_LEN];
    b[ELEMENT_LEN - 1] = k;
    SecretKey::from_bytes(&b).unwrap()
}

const GX: &str = "aa87ca22be8b05378eb1c71ef320ad746e1d3b628ba79b98\
                  59f741e082542a385502f25dbf55296c3a545e3872760ab7";
const GY: &str = "3617de4a96262c6f5d9e98bf9292dc29f8f41dbd289a147c\
                  e9da3113b5f0b8c00a60b1ce1d7e819d7a431d7c90ea0e5f";
/// The field prime, big-endian.
const P_HEX: &str = "ffffffffffffffffffffffffffffffffffffffffffffffff\
                     fffffffffffffffeffffffff0000000000000000ffffffff";

#[test]
fn montgomery_constants_match_the_plain_values() {
    assert_eq!(P384::GX, mont(GX));
    assert_eq!(P384::GY, mont(GY));
    let b = "b3312fa7e23ee7e4988e056be3f82d19181d9c6efe814112\
             0314088f5013875ac656398d8a2ed19d2a85c8edd3ec2aef";
    assert_eq!(P384::B, mont(b));
    let mut p = [0u8; ELEMENT_LEN];
    P384::FIELD.encode_be(&P, &mut p);
    assert_eq!(hex(&p), P_HEX);
    // (p - 2) and (p + 1) / 4, computed with Python integers
    let p2 = [
        0x00000000fffffffd,
        0xffffffff00000000,
        0xfffffffffffffffe,
        0xffffffffffffffff,
        0xffffffffffffffff,
        0xffffffffffffffff,
    ];
    let q = [
        0x0000000040000000,
        0xbfffffffc0000000,
        0xffffffffffffffff,
        0xffffffffffffffff,
        0xffffffffffffffff,
        0x3fffffffffffffff,
    ];
    assert_eq!(<P384 as Curve<6>>::INV_EXP, p2);
    assert_eq!(<P384 as Curve<6>>::SQRT_EXP, q);
    assert_eq!(P384::ORDER.modulus, N);
    assert!(Point::on_curve(&P384::GX, &P384::GY).reveal());
}

#[test]
fn multiples_of_the_generator() {
    let g = Point::GENERATOR;
    // [k]G, computed with Python integers
    let cases = [
        ("01", GX, GY),
        (
            "02",
            "08d999057ba3d2d969260045c55b97f089025959a6f434d6\
             51d207d19fb96e9e4fe0e86ebe0e64f85b96a9c75295df61",
            "8e80f1fa5b1b3cedb7bfe8dffd6dba74b275d875bc6cc43e\
             904e505f256ab4255ffd43e94d39e22d61501e700a940e80",
        ),
        (
            "03",
            "077a41d4606ffa1464793c7e5fdc7d98cb9d3910202dcd06\
             bea4f240d3566da6b408bbae5026580d02d7e5c70500c831",
            "c995f7ca0b0c42837d0bbe9602a9fc998520b41c85115aa5\
             f7684c0edc111eacc24abd6be4b5d298b65f28600a2f1df1",
        ),
        (
            "ffffffffffffffffffffffffffffffffffffffffffffffff\
             c7634d81f4372ddf581a0db248b0a77aecec196accc52972",
            GX,
            "c9e821b569d9d390a26167406d6d23d6070be242d765eb83\
             1625ceec4a0f473ef59f4e30e2817e6285bce2846f15f1a0",
        ),
        (
            "0123456789abcdeffedcba98765432100123456789abcdef\
             fedcba98765432100123456789abcdeffedcba9876543210",
            "0a4cef9076102c86e1cf7d1e8c64221ac5c342b6b0c622d3\
             46d3ccd2019e5c60de4579e4c58d24fb52ceb6fd8fb08768",
            "61fbcfe27429c3cec8df6c3b92a6f853f036a556e2670678\
             6321d9fe15c892c2bfd542750b33a209901291ab2d82d613",
        ),
    ];
    for (k, x, y) in cases {
        let k = format!("{k:0>96}");
        let got = affine(&scalar_mul(&g, &scalar(&k)));
        assert_eq!(got, Some((x.into(), y.into())), "k = {k}");
    }
    assert_eq!(affine(&scalar_mul(&g, &N)), None);
    assert_eq!(affine(&scalar_mul(&g, &[0; 6])), None);
    assert_eq!(affine(&g.add(&g.neg(Choice::TRUE))), None);
    assert_eq!(affine(&g.add(&g)), affine(&g.double()));
}

fn compress(uncompressed: &[u8]) -> Vec<u8> {
    let mut c = Vec::from(&uncompressed[..1 + ELEMENT_LEN]);
    c[0] = 0x02 | (uncompressed[UNCOMPRESSED_LEN - 1] & 1);
    c
}

#[test]
fn sec1_round_trips() {
    let (mut odd_seen, mut even_seen) = (false, false);
    for k in [1u8, 2, 3, 5, 6] {
        for negate in [false, true] {
            let mut key = key(k);
            if negate {
                let mut d = N;
                d[0] -= u64::from(k);
                key = SecretKey { d };
            }
            let public = key.public_key();
            let u = public.to_sec1_uncompressed();
            odd_seen |= u[UNCOMPRESSED_LEN - 1] & 1 == 1;
            even_seen |= u[UNCOMPRESSED_LEN - 1] & 1 == 0;
            assert_eq!(PublicKey::from_sec1(&u), Ok(public));
            assert_eq!(PublicKey::from_sec1(&compress(&u)), Ok(public), "k {k}");
        }
    }
    assert!(odd_seen && even_seen);
}

#[test]
fn sec1_rejects_bad_encodings() {
    let g = key(1).public_key().to_sec1_uncompressed();
    assert_eq!(hex(&g[1..1 + ELEMENT_LEN]), GX);
    let bad = |bytes: &[u8]| assert_eq!(PublicKey::from_sec1(bytes), Err(InvalidPublicKey));
    bad(&[]);
    bad(&[0x00]);
    bad(&g[..UNCOMPRESSED_LEN - 1]);
    bad(&[&g[..], &[0][..]].concat());
    for tag in [0x00, 0x01, 0x05, 0x06, 0x07] {
        let mut v = g;
        v[0] = tag;
        bad(&v);
    }
    let mut v = g;
    v[UNCOMPRESSED_LEN - 1] ^= 1;
    bad(&v);
    // x = 0 is on the curve, so x = p would decode if it were reduced
    let p = unhex(P_HEX);
    let zero_x = [&[0x02][..], &[0u8; ELEMENT_LEN]].concat();
    let on = PublicKey::from_sec1(&zero_x)
        .unwrap()
        .to_sec1_uncompressed();
    bad(&[&[0x02][..], &p].concat());
    bad(&[&[0x04][..], &p, &on[1 + ELEMENT_LEN..]].concat());
    bad(&[&g[..1 + ELEMENT_LEN], &p[..]].concat());
    // x = 1 has no point on the curve (x^3 - 3x + b is not a square)
    let mut one = [0u8; 1 + ELEMENT_LEN];
    one[0] = 0x02;
    one[ELEMENT_LEN] = 1;
    bad(&one);
    one[0] = 0x03;
    bad(&one);
}

#[test]
fn secret_key_range() {
    let mut n = [0u8; ELEMENT_LEN];
    P384::ORDER.encode_be(&N, &mut n);
    assert_eq!(SecretKey::from_bytes(&n).unwrap_err(), InvalidSecretKey);
    assert!(SecretKey::from_bytes(&[0; ELEMENT_LEN]).is_err());
    assert!(SecretKey::from_bytes(&[0xff; ELEMENT_LEN]).is_err());
    let mut nm1 = n;
    nm1[ELEMENT_LEN - 1] -= 1;
    assert_eq!(SecretKey::from_bytes(&nm1).unwrap().to_bytes(), nm1);
}

#[test]
fn agreement_is_symmetric_and_debug_hides_secrets() {
    let (a, b) = (key(5), key(7));
    let ka = a.agree(&b.public_key());
    let kb = b.agree(&a.public_key());
    assert_eq!(ka.as_bytes(), kb.as_bytes());
    // the x-coordinate of [35]G
    assert_eq!(
        ka.as_bytes(),
        &key(35).public_key().to_sec1_uncompressed()[1..49]
    );
    assert_eq!(format!("{a:?}"), "SecretKey");
    assert_eq!(format!("{ka:?}"), "SharedSecret");
    assert_eq!(
        format!("{:?}", a.public_key()),
        format!("PublicKey({})", hex(&a.public_key().to_sec1_uncompressed()))
    );
    assert_eq!(format!("{InvalidPublicKey}"), "invalid P-384 public key");
    assert_eq!(format!("{InvalidSecretKey}"), "invalid P-384 private key");
}
