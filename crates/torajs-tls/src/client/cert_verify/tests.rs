extern crate std;

use std::vec::Vec;

use torajs_x509::Cert;

use super::verify;
use crate::client::ClientConfig;
use crate::conn::cert_verify::{CERTIFICATE_VERIFY, Signer};
use crate::conn::certificate::{PeerKey, end_entity_key};
use crate::error::Error;
use crate::registry::SignatureScheme;

include!("vectors.rs");

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn hash() -> Vec<u8> {
    (0x40..0x60).collect()
}

fn key(cert: &str, min_rsa_bits: u16) -> Result<PeerKey, Error> {
    let der = unhex(cert);
    end_entity_key(&Cert::parse(&der).unwrap(), min_rsa_bits)
}

fn message(scheme: u16, signature: &[u8]) -> Vec<u8> {
    let len = 4 + signature.len();
    let mut m = std::vec![CERTIFICATE_VERIFY, 0, (len >> 8) as u8, len as u8];
    m.extend_from_slice(&scheme.to_be_bytes());
    m.extend_from_slice(&(signature.len() as u16).to_be_bytes());
    m.extend_from_slice(signature);
    m
}

fn check(cert: &str, scheme: u16, signature: &str) -> Result<(), Error> {
    let key = key(cert, 1024)?;
    verify(
        &message(scheme, &unhex(signature)),
        &ClientConfig::new(),
        &key,
        &hash(),
    )
    .map(|_| ())
}

const ECDSA_P256: u16 = 0x0403;
const ECDSA_P384: u16 = 0x0503;
const PSS_256: u16 = 0x0804;
const PSS_384: u16 = 0x0805;
const PSS_512: u16 = 0x0806;
const PKCS1_256: u16 = 0x0401;

#[test]
fn the_prefix_is_64_spaces_the_context_and_a_zero() {
    assert_eq!(Signer::Server.prefix()[..64], [b' '; 64]);
    assert_eq!(
        &Signer::Server.prefix()[64..97],
        b"TLS 1.3, server CertificateVerify"
    );
    assert_eq!(Signer::Server.prefix()[97], 0);
    assert_eq!(Signer::Client.prefix()[..64], [b' '; 64]);
    assert_eq!(
        &Signer::Client.prefix()[64..97],
        b"TLS 1.3, client CertificateVerify"
    );
    assert_eq!(Signer::Client.prefix()[97], 0);
}

#[test]
fn each_scheme_verifies_with_its_key() {
    let cases = [
        (CERT_P256, ECDSA_P256, SIG_ECDSA_P256),
        (CERT_P384, ECDSA_P384, SIG_ECDSA_P384),
        (CERT_RSA2048, PSS_256, SIG_PSS_256),
        (CERT_RSA2048, PSS_384, SIG_PSS_384),
        (CERT_RSA2048, PSS_512, SIG_PSS_512),
    ];
    for (cert, scheme, sig) in cases {
        assert_eq!(check(cert, scheme, sig), Ok(()), "{scheme:04x}");
        // one flipped bit anywhere in the signature
        let mut bad = unhex(sig);
        let last = bad.len() - 1;
        bad[last] ^= 1;
        let key = key(cert, 1024).unwrap();
        let result = verify(&message(scheme, &bad), &ClientConfig::new(), &key, &hash());
        assert_eq!(result, Err(Error::BadSignature), "{scheme:04x}");
        // a different transcript
        let mut other = hash();
        other[0] ^= 1;
        let result = verify(
            &message(scheme, &unhex(sig)),
            &ClientConfig::new(),
            &key,
            &other,
        );
        assert_eq!(result, Err(Error::BadSignature), "{scheme:04x}");
    }
    assert_eq!(
        Error::BadSignature.alert(),
        Some(crate::AlertDescription::DecryptError)
    );
}

#[test]
fn schemes_must_fit_the_key() {
    let cases = [
        // the curve is part of the ECDSA scheme (§4.2.3)
        (CERT_P256, ECDSA_P384, SIG_ECDSA_P256),
        (CERT_P384, ECDSA_P256, SIG_ECDSA_P384),
        (CERT_P256, PSS_256, SIG_ECDSA_P256),
        (CERT_RSA2048, ECDSA_P256, SIG_PSS_256),
        // PKCS #1 v1.5 is for certificates only (§4.4.3), even when the
        // signature itself is good
        (CERT_RSA2048, PKCS1_256, SIG_PKCS1_256),
        // ecdsa_sha1, rsa_pkcs1_sha1, ed25519, rsa_pss_pss_sha256: never
        // offered
        (CERT_P256, 0x0203, SIG_ECDSA_P256),
        (CERT_RSA2048, 0x0201, SIG_PKCS1_256),
        (CERT_P256, 0x0807, SIG_ECDSA_P256),
        (CERT_RSA2048, 0x0809, SIG_PSS_256),
    ];
    for (cert, scheme, sig) in cases {
        assert_eq!(
            check(cert, scheme, sig),
            Err(Error::IllegalParameter),
            "{scheme:04x}"
        );
    }
}

#[test]
fn the_scheme_must_have_been_offered() {
    let offered = [SignatureScheme::EcdsaSecp256r1Sha256];
    let config = ClientConfig::new()
        .with_signature_schemes(&offered)
        .unwrap();
    let key = key(CERT_RSA2048, 1024).unwrap();
    let message = message(PSS_256, &unhex(SIG_PSS_256));
    assert_eq!(
        verify(&message, &config, &key, &hash()),
        Err(Error::IllegalParameter)
    );
}

#[test]
fn malformed_messages_are_decode_errors() {
    let key = key(CERT_P256, 1024).unwrap();
    let good = message(ECDSA_P256, &unhex(SIG_ECDSA_P256));
    let config = ClientConfig::new();
    let mut long = good.clone();
    long.push(0);
    let mut cases = std::vec![good[..good.len() - 1].to_vec(), long, good[..5].to_vec()];
    // the inner length one too long
    let mut inner = good.clone();
    inner[7] += 1;
    cases.push(inner);
    for m in cases {
        assert_eq!(verify(&m, &config, &key, &hash()), Err(Error::DecodeError));
    }
    let mut other_type = good;
    other_type[0] = 20;
    assert_eq!(
        verify(&other_type, &config, &key, &hash()),
        Err(Error::UnexpectedMessage)
    );
}

#[test]
fn end_entity_keys_must_suit_tls() {
    assert!(key(CERT_P256, 1024).is_ok());
    assert!(key(CERT_P384, 1024).is_ok());
    assert!(key(CERT_RSA2048, 2048).is_ok());
    assert_eq!(
        key(CERT_RSA2048, 2049).err(),
        Some(Error::UnsupportedCertificate)
    );
    assert!(key(CERT_RSA1024, 1024).is_ok());
    assert_eq!(
        key(CERT_RSA1024, 2048).err(),
        Some(Error::UnsupportedCertificate)
    );
    assert_eq!(
        key(CERT_ED25519, 1024).err(),
        Some(Error::UnsupportedCertificate)
    );
    // key usage keyAgreement only, without digitalSignature
    assert_eq!(
        key(CERT_P256_NO_DS, 1024).err(),
        Some(Error::UnsupportedCertificate)
    );
    assert_eq!(
        Error::UnsupportedCertificate.alert(),
        Some(crate::AlertDescription::UnsupportedCertificate)
    );
}

#[test]
fn the_key_kept_is_the_whole_spki() {
    let der = unhex(CERT_RSA2048);
    let cert = Cert::parse(&der).unwrap();
    let key = end_entity_key(&cert, 1024).unwrap();
    assert_eq!(key.spki(), cert.spki());
}
