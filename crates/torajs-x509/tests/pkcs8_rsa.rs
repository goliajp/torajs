//! `pkcs8::OneAsymmetricKey` over RSA keys rebuilt from the parts of an
//! OpenSSL key with one field changed, and the key types' `Debug`, error
//! messages and auto traits.

// each test binary uses part of the shared builders
#[allow(dead_code)]
mod pkcs8_der;

use pkcs8_der::*;
use torajs_x509::Error;
use torajs_x509::oid;
use torajs_x509::pkcs8::{EcPrivateKey, OneAsymmetricKey, PrivateKey, RsaPrivateKey, Version};

#[test]
fn rsa_versions() {
    let parts = components(&rsa_parts(RSA));
    let alg = rsa_alg();
    let ok = rsa_inner(0, parts);
    assert!(OneAsymmetricKey::from_der(&wrap(0, &alg, &ok, &[])).is_ok());
    assert_eq!(
        err(&wrap(0, &alg, &rsa_inner(1, parts), &[])),
        Error::MultiPrimeRsaPrivateKey
    );
    assert_eq!(
        err(&wrap(0, &alg, &rsa_inner(2, parts), &[])),
        Error::UnsupportedPrivateKeyVersion
    );
    // otherPrimeInfos on a two-prime key; `ok` has a 4-byte header
    let mut with_others = ok[4..].to_vec();
    with_others.extend(seq(&[&seq(&[&int(&[3]), &int(&[1]), &int(&[1])])]));
    let inner = tlv(0x30, &with_others);
    assert_eq!(err(&wrap(0, &alg, &inner, &[])), Error::TrailingData);
}

#[test]
fn rsa_integers() {
    let parts = components(&rsa_parts(RSA));
    let alg = rsa_alg();
    let mut zero = parts;
    zero[2] = &[0];
    assert_eq!(
        err(&wrap(0, &alg, &rsa_inner(0, zero), &[])),
        Error::InvalidPrivateKey
    );
    // e = 65537 with a needless leading zero byte
    let mut fields = vec![int(&[0])];
    fields.extend(parts.iter().map(|i| int(i)));
    fields[2] = vec![0x02, 0x04, 0x00, 0x01, 0x00, 0x01];
    let inner = tlv(0x30, &fields.concat());
    assert_eq!(err(&wrap(0, &alg, &inner, &[])), Error::BadDer);
    // a negative d
    fields[2] = int(parts[1]);
    fields[3] = tlv(0x02, &[0x80, 0x01]);
    let inner = tlv(0x30, &fields.concat());
    assert_eq!(err(&wrap(0, &alg, &inner, &[])), Error::BadDer);
}

#[test]
fn rsa_algorithm_parameters() {
    let inner = rsa_inner(0, components(&rsa_parts(RSA)));
    let absent = seq(&[&oid(oid::RSA_ENCRYPTION)]);
    assert_eq!(
        err(&wrap(0, &absent, &inner, &[])),
        Error::UnsupportedPrivateKeyAlgorithm
    );
    let pss = |params: &[u8]| seq(&[&oid(oid::RSASSA_PSS), params]);
    let trailer_2 = seq(&[&tlv(0xa3, &int(&[2]))]);
    assert_eq!(
        err(&wrap(0, &pss(&trailer_2), &inner, &[])),
        Error::UnsupportedPrivateKeyAlgorithm
    );
    let not_mgf1 = seq(&[&tlv(
        0xa1,
        &seq(&[&oid(oid::SHA256), &seq(&[&oid(oid::SHA256)])]),
    )]);
    assert_eq!(
        err(&wrap(0, &pss(&not_mgf1), &inner, &[])),
        Error::UnsupportedPrivateKeyAlgorithm
    );
    assert_eq!(
        err(&wrap(0, &pss(&[0x05, 0x00]), &inner, &[])),
        Error::BadDer
    );
    let salt_only = seq(&[&tlv(0xa2, &int(&[32]))]);
    let der = wrap(0, &pss(&salt_only), &inner, &[]);
    let key = OneAsymmetricKey::from_der(&der).unwrap();
    assert!(matches!(
        key.private_key(),
        PrivateKey::RsaPss {
            params: Some(_),
            ..
        }
    ));
}

#[test]
fn rsa_v2_public_key() {
    let k = rsa_parts(RSA);
    let parts = components(&k);
    let inner = rsa_inner(0, parts);
    let alg = rsa_alg();
    let public = seq(&[&int(parts[0]), &int(parts[1])]);
    let der = wrap(1, &alg, &inner, &public_field(&public));
    let key = OneAsymmetricKey::from_der(&der).unwrap();
    assert_eq!(key.public_key(), Some(&public[..]));
    let wrong_e = seq(&[&int(parts[0]), &int(&[3])]);
    assert_eq!(
        err(&wrap(1, &alg, &inner, &public_field(&wrong_e))),
        Error::PublicKeyMismatch
    );
    assert_eq!(
        err(&wrap(1, &alg, &inner, &public_field(&[0x05, 0x00]))),
        Error::UnsupportedPublicKey
    );
}

#[test]
fn debug_leaves_secrets_out() {
    let (d, _) = p256_parts();
    let key = OneAsymmetricKey::from_der(P256).unwrap();
    let shown = format!("{key:?}");
    assert!(shown.contains("scalar: \"..\""));
    assert!(!shown.contains(&format!("{:?}", &d[..])));
    let shown = format!("{:?}", rsa_parts(RSA));
    assert!(shown.contains("modulus"));
    assert!(!shown.contains("private_exponent") && !shown.contains("prime1"));
}

#[test]
fn error_messages() {
    for (e, text) in [
        (
            Error::UnsupportedPrivateKeyAlgorithm,
            "unsupported private key algorithm",
        ),
        (
            Error::UnsupportedPrivateKeyVersion,
            "unsupported private key version",
        ),
        (
            Error::MultiPrimeRsaPrivateKey,
            "multi-prime RSA private key",
        ),
        (Error::InvalidPrivateKey, "invalid private key value"),
        (
            Error::PublicKeyMismatch,
            "public key does not match the private key",
        ),
    ] {
        assert_eq!(e.to_string(), text);
    }
    assert!(Error::PrivateKeyCurveMismatch.to_string().contains("curve"));
}

#[test]
fn key_types_are_send_sync_copy() {
    fn check<T: Send + Sync + Copy>() {}
    check::<OneAsymmetricKey<'static>>();
    check::<PrivateKey<'static>>();
    check::<EcPrivateKey<'static, 32>>();
    check::<RsaPrivateKey<'static>>();
    check::<Version>();
}
