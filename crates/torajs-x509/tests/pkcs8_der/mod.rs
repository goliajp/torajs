//! DER builders and the OpenSSL vectors shared by the PKCS #8 tests.

use torajs_x509::Error;
use torajs_x509::oid;
use torajs_x509::pkcs8::{OneAsymmetricKey, PrivateKey, RsaPrivateKey};

macro_rules! key {
    ($name:literal) => {
        include_bytes!(concat!("../data/pkcs8/", $name, ".der")).as_slice()
    };
}

pub const P256: &[u8] = key!("p256");
pub const P384: &[u8] = key!("p384");
pub const P384_TOPK8: &[u8] = key!("p384_topk8");
pub const RSA: &[u8] = key!("rsa2048");
pub const RSA_TOPK8: &[u8] = key!("rsa2048_topk8");
pub const RSA_PSS: &[u8] = key!("rsa_pss");
pub const RSA_PSS_SHA256: &[u8] = key!("rsa_pss_sha256");
pub const ED25519: &[u8] = key!("ed25519");

pub const SECP521R1: &[u8] = &[0x2b, 0x81, 0x04, 0x00, 0x23];

pub fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let len = content.len();
    if len < 0x80 {
        out.push(len as u8);
    } else {
        let bytes = len.to_be_bytes();
        let skip = bytes.iter().take_while(|&&b| b == 0).count();
        out.push(0x80 | (bytes.len() - skip) as u8);
        out.extend_from_slice(&bytes[skip..]);
    }
    out.extend_from_slice(content);
    out
}

pub fn seq(parts: &[&[u8]]) -> Vec<u8> {
    tlv(0x30, &parts.concat())
}

pub fn int(magnitude: &[u8]) -> Vec<u8> {
    if magnitude[0] & 0x80 != 0 {
        tlv(0x02, &[&[0][..], magnitude].concat())
    } else {
        tlv(0x02, magnitude)
    }
}

pub fn oid(id: &[u8]) -> Vec<u8> {
    tlv(0x06, id)
}

pub fn ec_alg(curve: &[u8]) -> Vec<u8> {
    seq(&[&oid(oid::EC_PUBLIC_KEY), &oid(curve)])
}

pub fn rsa_alg() -> Vec<u8> {
    seq(&[&oid(oid::RSA_ENCRYPTION), &[0x05, 0x00]])
}

/// `OneAsymmetricKey` with `tail` (attributes, publicKey) after the key.
pub fn wrap(version: u8, alg: &[u8], inner: &[u8], tail: &[u8]) -> Vec<u8> {
    seq(&[&int(&[version]), alg, &tlv(0x04, inner), tail])
}

/// The v2 `[1] publicKey` field.
pub fn public_field(key: &[u8]) -> Vec<u8> {
    tlv(0x81, &[&[0][..], key].concat())
}

/// `ECPrivateKey` with an optional `[0]` curve and `[1]` point.
pub fn ec_inner(version: u8, scalar: &[u8], curve: Option<&[u8]>, point: Option<&[u8]>) -> Vec<u8> {
    let params = curve.map(|c| tlv(0xa0, &oid(c))).unwrap_or_default();
    let public = point
        .map(|p| tlv(0xa1, &tlv(0x03, &[&[0][..], p].concat())))
        .unwrap_or_default();
    seq(&[&int(&[version]), &tlv(0x04, scalar), &params, &public])
}

pub fn p256_parts() -> ([u8; 32], Vec<u8>) {
    let key = OneAsymmetricKey::from_der(P256).unwrap();
    let PrivateKey::P256(ec) = key.private_key() else {
        panic!("not P-256")
    };
    (*ec.scalar(), ec.public_key().unwrap().to_vec())
}

pub fn rsa_parts(der: &[u8]) -> RsaPrivateKey<'_> {
    match OneAsymmetricKey::from_der(der).unwrap().private_key() {
        PrivateKey::Rsa(k) | PrivateKey::RsaPss { key: k, .. } => k,
        _ => panic!("not RSA"),
    }
}

pub fn rsa_inner(version: u8, ints: [&[u8]; 8]) -> Vec<u8> {
    let mut parts = vec![int(&[version])];
    parts.extend(ints.iter().map(|i| int(i)));
    tlv(0x30, &parts.concat())
}

pub fn components(k: &RsaPrivateKey<'_>) -> [&'static [u8]; 8] {
    // the keys borrow from 'static vectors
    let leak = |s: &[u8]| -> &'static [u8] { Vec::leak(s.to_vec()) };
    [
        leak(k.modulus()),
        leak(k.public_exponent()),
        leak(k.private_exponent()),
        leak(k.prime1()),
        leak(k.prime2()),
        leak(k.exponent1()),
        leak(k.exponent2()),
        leak(k.coefficient()),
    ]
}

pub fn err(der: &[u8]) -> Error {
    OneAsymmetricKey::from_der(der).unwrap_err()
}
