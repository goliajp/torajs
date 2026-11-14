//! `pkcs8::OneAsymmetricKey` over keys made with OpenSSL 4.1.0
//! (`tests/data/pkcs8/gen.sh`: `openssl genpkey`, and `openssl pkcs8
//! -topk8 -nocrypt` over a SEC1 and a PKCS #1 key), and over keys rebuilt
//! from their parts with one field changed.

// each test binary uses part of the shared builders
#[allow(dead_code)]
mod pkcs8_der;

use pkcs8_der::*;
use torajs_crypto::{p256, p384};
use torajs_x509::Error;
use torajs_x509::oid;
use torajs_x509::pkcs8::{OneAsymmetricKey, PrivateKey, Version};

#[test]
fn p256_from_openssl() {
    let key = OneAsymmetricKey::from_der(P256).unwrap();
    assert_eq!(key.version(), Version::V1);
    assert_eq!(key.public_key(), None);
    let PrivateKey::P256(ec) = key.private_key() else {
        panic!("not P-256")
    };
    let secret = p256::SecretKey::from_bytes(ec.scalar()).unwrap();
    let point = ec.public_key().expect("OpenSSL writes the public key");
    assert_eq!(point, secret.public_key().to_sec1_uncompressed());
}

#[test]
fn p384_from_openssl_and_topk8() {
    for der in [P384, P384_TOPK8] {
        let key = OneAsymmetricKey::from_der(der).unwrap();
        let PrivateKey::P384(ec) = key.private_key() else {
            panic!("not P-384")
        };
        let secret = p384::SecretKey::from_bytes(ec.scalar()).unwrap();
        assert_eq!(
            ec.public_key().unwrap(),
            secret.public_key().to_sec1_uncompressed()
        );
    }
}

#[test]
fn rsa_from_openssl_and_topk8() {
    for der in [RSA, RSA_TOPK8] {
        let key = OneAsymmetricKey::from_der(der).unwrap();
        let PrivateKey::Rsa(k) = key.private_key() else {
            panic!("not rsaEncryption")
        };
        assert_eq!(k.modulus().len(), 256);
        assert!(k.modulus()[0] & 0x80 != 0);
        assert_eq!(k.public_exponent(), [0x01, 0x00, 0x01]);
        for part in [k.prime1(), k.prime2()] {
            assert!((127..=128).contains(&part.len()));
        }
    }
}

#[test]
fn rsa_pss_with_and_without_parameters() {
    let key = OneAsymmetricKey::from_der(RSA_PSS).unwrap();
    assert!(matches!(
        key.private_key(),
        PrivateKey::RsaPss { params: None, .. }
    ));
    let key = OneAsymmetricKey::from_der(RSA_PSS_SHA256).unwrap();
    let PrivateKey::RsaPss {
        key: k,
        params: Some(params),
    } = key.private_key()
    else {
        panic!("not a restricted RSASSA-PSS key")
    };
    assert_eq!(k.modulus().len(), 256);
    assert_eq!(params[0], 0x30);
    // the identifier of the restriction: sha256 inside [0]
    assert!(params.windows(oid::SHA256.len()).any(|w| w == oid::SHA256));
}

#[test]
fn ed25519_is_unsupported() {
    assert_eq!(err(ED25519), Error::UnsupportedPrivateKeyAlgorithm);
}

#[test]
fn unknown_curve_and_missing_parameters_are_unsupported() {
    let (d, _) = p256_parts();
    let inner = ec_inner(1, &d, None, None);
    assert_eq!(
        err(&wrap(0, &ec_alg(SECP521R1), &inner, &[])),
        Error::UnsupportedPrivateKeyAlgorithm
    );
    let no_params = seq(&[&oid(oid::EC_PUBLIC_KEY)]);
    assert_eq!(
        err(&wrap(0, &no_params, &inner, &[])),
        Error::UnsupportedPrivateKeyAlgorithm
    );
}

#[test]
fn rebuilt_p256_round_trips() {
    let (d, point) = p256_parts();
    let inner = ec_inner(1, &d, Some(oid::SECP256R1), Some(&point));
    let der = wrap(0, &ec_alg(oid::SECP256R1), &inner, &[]);
    let key = OneAsymmetricKey::from_der(&der).unwrap();
    assert!(matches!(key.private_key(), PrivateKey::P256(_)));
}

#[test]
fn bad_lengths_and_trailing_bytes() {
    let mut longer = P256.to_vec();
    longer[2] += 1;
    assert_eq!(err(&longer), Error::BadDer);
    assert_eq!(err(&P256[..P256.len() - 1]), Error::BadDer);
    let mut trailing = P256.to_vec();
    trailing.push(0);
    assert_eq!(err(&trailing), Error::TrailingData);
    // a field after publicKey
    let (d, _) = p256_parts();
    let inner = ec_inner(1, &d, None, None);
    let extra = wrap(1, &ec_alg(oid::SECP256R1), &inner, &[0x05, 0x00]);
    assert_eq!(err(&extra), Error::TrailingData);
}

#[test]
fn outer_version() {
    let (d, _) = p256_parts();
    let inner = ec_inner(1, &d, None, None);
    let alg = ec_alg(oid::SECP256R1);
    assert_eq!(
        err(&wrap(2, &alg, &inner, &[])),
        Error::UnsupportedPrivateKeyVersion
    );
    // INTEGER 0 padded with a zero byte
    let padded = seq(&[&[0x02, 0x02, 0x00, 0x00], &alg, &tlv(0x04, &inner)]);
    assert_eq!(err(&padded), Error::BadDer);
    let negative = seq(&[&[0x02, 0x01, 0xff], &alg, &tlv(0x04, &inner)]);
    assert_eq!(err(&negative), Error::BadDer);
}

#[test]
fn attributes_are_skipped() {
    let (d, _) = p256_parts();
    let inner = ec_inner(1, &d, None, None);
    let attrs = tlv(0xa0, &seq(&[&oid(oid::SHA256), &tlv(0x31, &[0x05, 0x00])]));
    let der = wrap(0, &ec_alg(oid::SECP256R1), &inner, &attrs);
    let key = OneAsymmetricKey::from_der(&der);
    assert!(key.is_ok());
}

#[test]
fn v2_public_key() {
    let (d, point) = p256_parts();
    let inner = ec_inner(1, &d, None, None);
    let alg = ec_alg(oid::SECP256R1);
    let der = wrap(1, &alg, &inner, &public_field(&point));
    let key = OneAsymmetricKey::from_der(&der).unwrap();
    assert_eq!(key.version(), Version::V2);
    assert_eq!(key.public_key(), Some(&point[..]));
    // RFC 5958 §2: publicKey requires v2
    assert_eq!(
        err(&wrap(0, &alg, &inner, &public_field(&point))),
        Error::BadDer
    );
    // a v2 key need not carry it
    assert!(OneAsymmetricKey::from_der(&wrap(1, &alg, &inner, &[])).is_ok());
    // unused bits in the public key BIT STRING
    let odd = tlv(0x81, &[&[1][..], &point].concat());
    assert_eq!(err(&wrap(1, &alg, &inner, &odd)), Error::BadDer);
}

#[test]
fn v2_public_key_of_another_key() {
    let (d, _) = p256_parts();
    let other = p256::SecretKey::from_bytes(&[7; 32]).unwrap().public_key();
    let inner = ec_inner(1, &d, None, None);
    let alg = ec_alg(oid::SECP256R1);
    let tail = public_field(&other.to_sec1_uncompressed());
    assert_eq!(err(&wrap(1, &alg, &inner, &tail)), Error::PublicKeyMismatch);
    // not a point at all
    let tail = public_field(&[0x04, 1, 2, 3]);
    assert_eq!(
        err(&wrap(1, &alg, &inner, &tail)),
        Error::UnsupportedPublicKey
    );
}

#[test]
fn ec_inner_public_key_of_another_key() {
    let (d, point) = p256_parts();
    let other = p256::SecretKey::from_bytes(&[7; 32]).unwrap().public_key();
    let inner = ec_inner(1, &d, None, Some(&other.to_sec1_uncompressed()));
    let alg = ec_alg(oid::SECP256R1);
    assert_eq!(err(&wrap(0, &alg, &inner, &[])), Error::PublicKeyMismatch);
    // the inner key is right and the v2 one is not
    let inner = ec_inner(1, &d, None, Some(&point));
    let tail = public_field(&other.to_sec1_uncompressed());
    assert_eq!(err(&wrap(1, &alg, &inner, &tail)), Error::PublicKeyMismatch);
}

#[test]
fn ec_inner_version_and_scalar() {
    let (d, _) = p256_parts();
    let alg = ec_alg(oid::SECP256R1);
    let bad = |inner: Vec<u8>| err(&wrap(0, &alg, &inner, &[]));
    assert_eq!(
        bad(ec_inner(0, &d, None, None)),
        Error::UnsupportedPrivateKeyVersion
    );
    assert_eq!(
        bad(ec_inner(2, &d, None, None)),
        Error::UnsupportedPrivateKeyVersion
    );
    assert_eq!(
        bad(ec_inner(1, &d[1..], None, None)),
        Error::InvalidPrivateKey
    );
    assert_eq!(
        bad(ec_inner(1, &[d.as_slice(), &[0]].concat(), None, None)),
        Error::InvalidPrivateKey
    );
    assert_eq!(
        bad(ec_inner(1, &[0; 32], None, None)),
        Error::InvalidPrivateKey
    );
    assert_eq!(
        bad(ec_inner(1, &[0xff; 32], None, None)),
        Error::InvalidPrivateKey
    );
    // a P-256 scalar under a P-384 algorithm is too short
    let p384 = ec_alg(oid::SECP384R1);
    assert_eq!(
        err(&wrap(0, &p384, &ec_inner(1, &d, None, None), &[])),
        Error::InvalidPrivateKey
    );
}

#[test]
fn ec_curve_mismatch() {
    let (d, _) = p256_parts();
    let alg = ec_alg(oid::SECP256R1);
    let inner = ec_inner(1, &d, Some(oid::SECP384R1), None);
    assert_eq!(
        err(&wrap(0, &alg, &inner, &[])),
        Error::PrivateKeyCurveMismatch
    );
    // implicitCurve (NULL) in place of a named curve
    let null_params = tlv(0xa0, &[0x05, 0x00]);
    let inner = seq(&[&int(&[1]), &tlv(0x04, &d), &null_params]);
    assert_eq!(
        err(&wrap(0, &alg, &inner, &[])),
        Error::PrivateKeyCurveMismatch
    );
}
