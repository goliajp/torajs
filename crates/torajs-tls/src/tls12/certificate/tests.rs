extern crate std;

use std::vec;
use std::vec::Vec;

use torajs_x509::{Cert, ServerName, UnixTime};

use super::{CertCheck, EMPTY_CERTIFICATE, read, read_request};
use crate::cipher_suite::CipherSuite;
use crate::client::ServerCertVerifier;
use crate::client::certificate::Authority;
use crate::conn::certificate::{KeyKind, MAX_INTERMEDIATES};
use crate::error::Error;
use crate::registry::NamedGroup;
use crate::rejection::Rejection;

const P256: &[u8] = include_bytes!("../../../tests/data/server/p256.crt.der");
const P384: &[u8] = include_bytes!("../../../tests/data/server/p384.crt.der");
const RSA: &[u8] = include_bytes!("../../../tests/data/server/rsa2048.crt.der");

struct Verdict(Option<Rejection>);

impl ServerCertVerifier for Verdict {
    fn verify_server_cert<'a>(
        &self,
        _: &Cert<'a>,
        _: &[&'a [u8]],
        _: &ServerName<'_>,
        _: UnixTime,
    ) -> Result<(), Rejection> {
        self.0.map_or(Ok(()), Err)
    }
}

fn authority(verdict: Option<Rejection>) -> Authority<'static, Verdict> {
    Authority {
        verifier: Verdict(verdict),
        server_name: ServerName::try_from("example.com").unwrap(),
        now: UnixTime::from_secs(1_800_000_000),
    }
}

fn message(certs: &[&[u8]]) -> Vec<u8> {
    let mut list = Vec::new();
    for c in certs {
        list.extend_from_slice(&(c.len() as u32).to_be_bytes()[1..]);
        list.extend_from_slice(c);
    }
    let mut body = (list.len() as u32).to_be_bytes()[1..].to_vec();
    body.extend_from_slice(&list);
    let mut m = vec![11];
    m.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
    m.extend_from_slice(&body);
    m
}

fn check(suite: CipherSuite, groups: &[NamedGroup]) -> CertCheck<'_> {
    CertCheck {
        min_rsa_bits: 1024,
        groups,
        suite,
    }
}

const ALL: &[NamedGroup] = NamedGroup::DEFAULT;

#[test]
fn a_key_that_fits_the_suite_is_taken() {
    let ecdsa = check(CipherSuite::EcdheEcdsaAes128GcmSha256, ALL);
    let rsa = check(CipherSuite::EcdheRsaAes128GcmSha256, ALL);
    let a = authority(None);
    assert_eq!(
        read(&message(&[P256]), &ecdsa, &a).unwrap().kind,
        KeyKind::P256
    );
    assert_eq!(
        read(&message(&[P384, RSA]), &ecdsa, &a).unwrap().kind,
        KeyKind::P384
    );
    assert_eq!(read(&message(&[RSA]), &rsa, &a).unwrap().kind, KeyKind::Rsa);
}

#[test]
fn a_key_of_the_other_kind_or_an_unoffered_curve_is_an_illegal_parameter() {
    let a = authority(None);
    let ecdsa = check(CipherSuite::EcdheEcdsaAes256GcmSha384, ALL);
    let rsa = check(CipherSuite::EcdheRsaChaCha20Poly1305Sha256, ALL);
    assert_eq!(
        read(&message(&[RSA]), &ecdsa, &a).err(),
        Some(Error::IllegalParameter)
    );
    assert_eq!(
        read(&message(&[P256]), &rsa, &a).err(),
        Some(Error::IllegalParameter)
    );
    let no_p384 = [NamedGroup::X25519, NamedGroup::Secp256r1];
    let ecdsa = check(CipherSuite::EcdheEcdsaAes128GcmSha256, &no_p384);
    assert_eq!(
        read(&message(&[P384]), &ecdsa, &a).err(),
        Some(Error::IllegalParameter)
    );
}

#[test]
fn the_list_is_checked_before_the_chain() {
    let a = authority(None);
    let c = check(CipherSuite::EcdheEcdsaAes128GcmSha256, ALL);
    assert_eq!(read(&message(&[]), &c, &a).err(), Some(Error::DecodeError));
    assert_eq!(
        read(&message(&[P256, b""]), &c, &a).err(),
        Some(Error::DecodeError)
    );
    let many = vec![P256; 2 + MAX_INTERMEDIATES];
    assert_eq!(
        read(&message(&many), &c, &a).err(),
        Some(Error::UnsupportedCertificate)
    );
    let mut trailing = message(&[P256]);
    trailing.push(0);
    trailing[3] += 1;
    assert_eq!(read(&trailing, &c, &a).err(), Some(Error::DecodeError));
    let refused = authority(Some(Rejection::from(torajs_x509::Error::UnknownIssuer)));
    assert_eq!(
        read(&message(&[P256]), &c, &refused).err(),
        Some(Error::Certificate(torajs_x509::Error::UnknownIssuer))
    );
}

fn request(types: &[u8], schemes: &[u8], authorities: &[u8]) -> Vec<u8> {
    let mut body = vec![types.len() as u8];
    body.extend_from_slice(types);
    body.extend_from_slice(&(schemes.len() as u16).to_be_bytes());
    body.extend_from_slice(schemes);
    body.extend_from_slice(&(authorities.len() as u16).to_be_bytes());
    body.extend_from_slice(authorities);
    let mut m = vec![13, 0, 0, body.len() as u8];
    m.extend_from_slice(&body);
    m
}

#[test]
fn a_certificate_request_is_checked_and_answered_empty() {
    assert_eq!(
        read_request(&request(&[1, 64], &[4, 3, 8, 4], &[0, 2, 0x30, 0])),
        Ok(())
    );
    assert_eq!(read_request(&request(&[1], &[4, 1], &[])), Ok(()));
    let bad = [
        request(&[], &[4, 1], &[]),
        request(&[1], &[], &[]),
        request(&[1], &[4, 1, 5], &[]),
        request(&[1], &[4, 1], &[0, 0]),
        request(&[1], &[4, 1], &[0, 3, 0]),
    ];
    for m in bad {
        assert_eq!(read_request(&m), Err(Error::DecodeError), "{m:?}");
    }
    assert_eq!(EMPTY_CERTIFICATE, [11, 0, 0, 3, 0, 0, 0]);
}
