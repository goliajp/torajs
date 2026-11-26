extern crate std;

use std::vec::Vec;

use torajs_x509::Cert;

use super::{KxCheck, algorithm, read};
use crate::conn::certificate::{KeyKind, PeerKey, end_entity_key};
use crate::error::Error;
use crate::registry::{NamedGroup, SignatureScheme};

include!("../../../tests/data/tls12_ske.rs");

const P256: &[u8] = include_bytes!("../../../tests/data/server/p256.crt.der");
const P384: &[u8] = include_bytes!("../../../tests/data/server/p384.crt.der");
const RSA: &[u8] = include_bytes!("../../../tests/data/server/rsa2048.crt.der");

const ALL_CASES: [(&str, &str); 9] = [
    SKE_ECDSA_P256_SHA256,
    SKE_ECDSA_P384_SHA384,
    SKE_ECDSA_P384_SHA256,
    SKE_PSS_SHA256,
    SKE_PSS_SHA384,
    SKE_PSS_SHA512,
    SKE_PKCS1_SHA256,
    SKE_PKCS1_SHA384,
    SKE_PKCS1_SHA512,
];

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn key(name: &str) -> PeerKey {
    let der = match name {
        "p256" => P256,
        "p384" => P384,
        _ => RSA,
    };
    end_entity_key(&Cert::parse(der).unwrap(), 1024).unwrap()
}

fn randoms() -> ([u8; 32], [u8; 32]) {
    (
        unhex(SKE_CLIENT_RANDOM).try_into().unwrap(),
        unhex(SKE_SERVER_RANDOM).try_into().unwrap(),
    )
}

fn run(
    message: &[u8],
    key: &PeerKey,
    groups: &[NamedGroup],
    schemes: &[SignatureScheme],
) -> Result<SignatureScheme, Error> {
    let (client_random, server_random) = randoms();
    let check = KxCheck {
        groups,
        schemes,
        client_random: &client_random,
        server_random: &server_random,
    };
    read(message, &check, key).map(|p| {
        assert_eq!((p.group, p.public.len()), (NamedGroup::X25519, 32));
        p.scheme
    })
}

fn default(message: &[u8], key: &PeerKey) -> Result<SignatureScheme, Error> {
    run(message, key, NamedGroup::DEFAULT, SignatureScheme::DEFAULT)
}

#[test]
fn every_offered_scheme_verifies() {
    let want = [
        SignatureScheme::EcdsaSecp256r1Sha256,
        SignatureScheme::EcdsaSecp384r1Sha384,
        SignatureScheme::EcdsaSecp256r1Sha256,
        SignatureScheme::RsaPssRsaeSha256,
        SignatureScheme::RsaPssRsaeSha384,
        SignatureScheme::RsaPssRsaeSha512,
        SignatureScheme::RsaPkcs1Sha256,
        SignatureScheme::RsaPkcs1Sha384,
        SignatureScheme::RsaPkcs1Sha512,
    ];
    for ((name, hex), scheme) in ALL_CASES.into_iter().zip(want) {
        assert_eq!(
            default(&unhex(hex), &key(name)),
            Ok(scheme),
            "{name} {scheme}"
        );
    }
}

#[test]
fn every_scheme_a_client_can_offer_maps_to_an_algorithm() {
    // a scheme the ClientHello may send must verify in a ServerKeyExchange
    for &scheme in SignatureScheme::DEFAULT {
        let rsa = algorithm(scheme, KeyKind::Rsa).is_some();
        let ec = algorithm(scheme, KeyKind::P256).is_some()
            && algorithm(scheme, KeyKind::P384).is_some();
        assert!(rsa != ec, "{scheme}");
    }
    assert_eq!(SignatureScheme::DEFAULT.len(), 8);
}

#[test]
fn a_bad_signature_is_a_decrypt_error() {
    let (name, hex) = SKE_PKCS1_SHA256;
    let mut message = unhex(hex);
    let last = message.len() - 1;
    message[last] ^= 1;
    assert_eq!(default(&message, &key(name)), Err(Error::BadSignature));
    // a changed public key breaks the signature too
    let mut message = unhex(hex);
    message[10] ^= 1;
    assert_eq!(default(&message, &key(name)), Err(Error::BadSignature));
}

#[test]
fn scheme_and_curve_checks_come_before_the_signature() {
    let (name, hex) = SKE_ECDSA_P256_SHA256;
    let message = unhex(hex);
    let k = key(name);
    // the scheme was not offered
    let only_rsa = [SignatureScheme::RsaPssRsaeSha256];
    assert_eq!(
        run(&message, &k, NamedGroup::DEFAULT, &only_rsa),
        Err(Error::IllegalParameter)
    );
    // the curve was not offered
    let nist = [NamedGroup::Secp256r1];
    assert_eq!(
        run(&message, &k, &nist, SignatureScheme::DEFAULT),
        Err(Error::IllegalParameter)
    );
    // the scheme does not fit the key
    assert_eq!(
        default(&message, &key("rsa2048")),
        Err(Error::IllegalParameter)
    );
    let (_, pss) = SKE_PSS_SHA256;
    assert_eq!(default(&unhex(pss), &k), Err(Error::IllegalParameter));
}

/// `message` with its `ServerECDHParams` replaced by `params`.
fn with_params(message: &[u8], params: &[u8]) -> Vec<u8> {
    let mut body = params.to_vec();
    body.extend_from_slice(&message[4 + 36..]);
    let mut out = std::vec![12];
    out.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
    out.extend_from_slice(&body);
    out
}

#[test]
fn malformed_params_are_refused() {
    let (name, hex) = SKE_ECDSA_P256_SHA256;
    let message = unhex(hex);
    let k = key(name);
    let mut x25519 = std::vec![3, 0, 0x1d, 32];
    x25519.extend_from_slice(&[9; 32]);
    let mut curve_type = x25519.clone();
    curve_type[0] = 1;
    let mut short = std::vec![3, 0, 0x1d, 31];
    short.extend_from_slice(&[9; 31]);
    let mut p256 = std::vec![3, 0, 0x17, 65, 2];
    p256.extend_from_slice(&[1; 64]);
    let mut p384_short = std::vec![3, 0, 0x18, 65, 4];
    p384_short.extend_from_slice(&[1; 64]);
    let unknown = [3, 0, 0x19, 1, 4];
    for params in [&curve_type[..], &short, &p256, &p384_short, &unknown] {
        assert_eq!(
            default(&with_params(&message, params), &k),
            Err(Error::IllegalParameter),
            "{params:?}"
        );
    }
    assert_eq!(
        default(&with_params(&message, &[3, 0, 0x1d, 0]), &k),
        Err(Error::DecodeError)
    );
    let mut trailing = message.clone();
    trailing.push(0);
    trailing[3] += 1;
    assert_eq!(default(&trailing, &k), Err(Error::DecodeError));
    assert_eq!(
        default(&message[..message.len() - 1], &k),
        Err(Error::DecodeError)
    );
}
