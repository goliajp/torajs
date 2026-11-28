//! `TrustAnchor::from_root_cert_der`: the roots a root store leaves out,
//! over assembled certificates and over the x509-limbo cases that expect
//! them refused.

mod built;
// the shared reader also decodes hex, which limbo data does not use
#[allow(dead_code)]
#[path = "../src/test_json.rs"]
mod json;
#[allow(dead_code)]
mod limbo;

use built::{V3, ext};
use torajs_x509::{Error, TrustAnchor, UnixTime, oid};

const TRUE: &[u8] = &[0x01, 0x01, 0xff];
// BasicConstraints ::= SEQUENCE { cA TRUE }
const BC_CA: &[u8] = &[0x30, 0x03, 0x01, 0x01, 0xff];
// KeyUsage BIT STRING: keyCertSign | cRLSign, and digitalSignature alone
const KU_CERT_SIGN: &[u8] = &[0x03, 0x02, 0x01, 0x06];
const KU_DIGITAL_SIGNATURE: &[u8] = &[0x03, 0x02, 0x07, 0x80];
const PRIVATE: &[u8] = &[0x2b, 0x06, 0x01, 0x04, 0x01, 0x83, 0xb2, 0x03, 0x01];
const KEY_ID: &[u8] = &[0x04, 0x01, 0xaa];
// AuthorityKeyIdentifier ::= SEQUENCE { [0] keyIdentifier }
const AKI: &[u8] = &[0x30, 0x03, 0x80, 0x01, 0xaa];

// 2026-06-01T00:00:00Z, inside the assembled validity 2026-01-01..2027-01-01
const NOW: UnixTime = UnixTime::from_secs(1_780_272_000);
// notAfter 270101000000Z
const NOT_AFTER: u64 = 1_798_761_600;

fn root(exts: &[Vec<u8>]) -> Vec<u8> {
    built::build(V3, &[], Some(&exts.concat()), b"270101000000Z")
}

fn ca() -> Vec<u8> {
    ext(oid::BASIC_CONSTRAINTS, TRUE, BC_CA)
}

fn load(der: &[u8], now: UnixTime) -> Result<(), Error> {
    TrustAnchor::from_root_cert_der(der, now).map(|_| ())
}

#[test]
fn a_ca_root_loads() {
    let der = root(&[ca(), ext(oid::KEY_USAGE, TRUE, KU_CERT_SIGN)]);
    let anchor = TrustAnchor::from_root_cert_der(&der, NOW).unwrap();
    assert_eq!(anchor, TrustAnchor::from_cert_der(&der).unwrap());
    assert_eq!(anchor.not_after(), Some(UnixTime::from_secs(NOT_AFTER)));
    // non-critical key identifiers and no key usage at all are fine
    let der = root(&[
        ca(),
        ext(oid::SUBJECT_KEY_IDENTIFIER, &[], KEY_ID),
        ext(oid::AUTHORITY_KEY_IDENTIFIER, &[], AKI),
    ]);
    assert_eq!(load(&der, NOW), Ok(()));
}

#[test]
fn an_expired_root() {
    let der = root(&[ca()]);
    assert_eq!(load(&der, UnixTime::from_secs(NOT_AFTER)), Ok(()));
    assert_eq!(
        load(&der, UnixTime::from_secs(NOT_AFTER + 1)),
        Err(Error::CertExpired)
    );
    // notBefore is not compared
    assert_eq!(load(&der, UnixTime::from_secs(0)), Ok(()));
}

#[test]
fn a_root_without_basic_constraints() {
    assert_eq!(
        load(&root(&[]), NOW),
        Err(Error::RootMissingBasicConstraints)
    );
    let ku_only = root(&[ext(oid::KEY_USAGE, TRUE, KU_CERT_SIGN)]);
    assert_eq!(load(&ku_only, NOW), Err(Error::RootMissingBasicConstraints));
}

#[test]
fn a_root_that_is_not_a_ca() {
    for bc in [&[0x30, 0x00][..], &[0x30, 0x03, 0x01, 0x01, 0x00]] {
        let der = root(&[ext(oid::BASIC_CONSTRAINTS, TRUE, bc)]);
        assert_eq!(load(&der, NOW), Err(Error::RootNotCa));
    }
}

#[test]
fn a_root_whose_key_usage_cannot_sign_certificates() {
    let der = root(&[ca(), ext(oid::KEY_USAGE, TRUE, KU_DIGITAL_SIGNATURE)]);
    assert_eq!(load(&der, NOW), Err(Error::IssuerNotCertSigner));
}

#[test]
fn a_root_with_an_unknown_critical_extension() {
    let der = root(&[ca(), ext(PRIVATE, TRUE, &[0x05, 0x00])]);
    assert_eq!(load(&der, NOW), Err(Error::UnsupportedCriticalExtension));
    assert!(TrustAnchor::from_cert_der(&der).is_ok());
}

#[test]
fn a_root_with_critical_key_identifiers() {
    let aki = root(&[ca(), ext(oid::AUTHORITY_KEY_IDENTIFIER, TRUE, AKI)]);
    assert_eq!(load(&aki, NOW), Err(Error::CriticalAuthorityKeyIdentifier));
    let ski = root(&[ca(), ext(oid::SUBJECT_KEY_IDENTIFIER, TRUE, KEY_ID)]);
    assert_eq!(load(&ski, NOW), Err(Error::CriticalSubjectKeyIdentifier));
    // the lenient constructor still ignores them
    assert!(TrustAnchor::from_cert_der(&aki).is_ok());
    assert!(TrustAnchor::from_cert_der(&ski).is_ok());
}

#[test]
fn the_limbo_roots_refused_as_anchors() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/limbo/limbo-subset.json"
    );
    let doc = limbo::load(path);
    let expected = [
        ("rfc5280::validity::expired-root", Error::CertExpired),
        (
            "rfc5280::root-missing-basic-constraints",
            Error::RootMissingBasicConstraints,
        ),
        (
            "rfc5280::root-inconsistent-ca-extensions",
            Error::IssuerNotCertSigner,
        ),
        (
            "rfc5280::unknown-critical-extension-root",
            Error::UnsupportedCriticalExtension,
        ),
        (
            "rfc5280::aki::critical-aki",
            Error::CriticalAuthorityKeyIdentifier,
        ),
        (
            "rfc5280::ski::critical-ski",
            Error::CriticalSubjectKeyIdentifier,
        ),
    ];
    for (id, error) in expected {
        let case = doc
            .get("testcases")
            .arr()
            .iter()
            .find(|c| c.get("id").str() == id)
            .unwrap_or_else(|| panic!("{id} not in the subset"));
        let roots = limbo::trusted_certs(case);
        assert_eq!(roots.len(), 1, "{id}");
        let now = limbo::validation_time(case);
        assert_eq!(load(&roots[0], now), Err(error), "{id}");
        assert!(TrustAnchor::from_cert_der(&roots[0]).is_ok(), "{id}");
    }
}
