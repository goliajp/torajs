//! Document-signing paths, over the OpenSSL-made certificates in
//! `data/certs/docsign` (see `gen.sh`): a P-256 root without extended key
//! usage, intermediates that share one subject and key and differ only in
//! extended key usage, and leaves likewise, valid in 2026, plus one leaf
//! that was valid only in 2020.

use std::time::{SystemTime, UNIX_EPOCH};
use torajs_x509::ext::{ExtendedKeyUsage, KeyUsage};
use torajs_x509::{Budget, Cert, Error, TrustAnchor, UnixTime, Verifier, oid};

const ROOT: &[u8] = include_bytes!("data/certs/docsign/root.der");
const INTER_NONE: &[u8] = include_bytes!("data/certs/docsign/inter_none.der");
const INTER_ANY: &[u8] = include_bytes!("data/certs/docsign/inter_any.der");
const INTER_EMAIL: &[u8] = include_bytes!("data/certs/docsign/inter_email.der");
const INTER_DOCSIGN: &[u8] = include_bytes!("data/certs/docsign/inter_docsign.der");
const INTER_ADOBE: &[u8] = include_bytes!("data/certs/docsign/inter_adobe.der");
const INTER_MS: &[u8] = include_bytes!("data/certs/docsign/inter_ms.der");
const INTER_SERVER: &[u8] = include_bytes!("data/certs/docsign/inter_server.der");
const LEAF_NONE: &[u8] = include_bytes!("data/certs/docsign/leaf_none.der");
const LEAF_ANY: &[u8] = include_bytes!("data/certs/docsign/leaf_any.der");
const LEAF_EMAIL: &[u8] = include_bytes!("data/certs/docsign/leaf_email.der");
const LEAF_DOCSIGN: &[u8] = include_bytes!("data/certs/docsign/leaf_docsign.der");
const LEAF_ADOBE: &[u8] = include_bytes!("data/certs/docsign/leaf_adobe.der");
const LEAF_MS: &[u8] = include_bytes!("data/certs/docsign/leaf_ms.der");
const LEAF_SERVER: &[u8] = include_bytes!("data/certs/docsign/leaf_server.der");
const LEAF_CLIENT: &[u8] = include_bytes!("data/certs/docsign/leaf_client.der");
const LEAF_CODE: &[u8] = include_bytes!("data/certs/docsign/leaf_code.der");
const LEAF_TIMESTAMP: &[u8] = include_bytes!("data/certs/docsign/leaf_timestamp.der");
const LEAF_SERVER_EMAIL: &[u8] = include_bytes!("data/certs/docsign/leaf_server_email.der");
const LEAF_EXPIRED: &[u8] = include_bytes!("data/certs/docsign/leaf_expired.der");

const INTERS: [&[u8]; 7] = [
    INTER_NONE,
    INTER_ANY,
    INTER_EMAIL,
    INTER_DOCSIGN,
    INTER_ADOBE,
    INTER_MS,
    INTER_SERVER,
];

fn at(t: &[u8]) -> UnixTime {
    UnixTime::from_generalized_time(t).unwrap()
}

fn signed() -> UnixTime {
    at(b"20260601000000Z")
}

fn sign_at(leaf: &[u8], inters: &[&[u8]], t: UnixTime) -> Result<(), Error> {
    let anchors = [TrustAnchor::from_cert_der(ROOT).unwrap()];
    Verifier::new(&anchors)
        .verify_document_signing_cert(&Cert::parse(leaf).unwrap(), inters, t)
        .map(|_| ())
}

fn sign(leaf: &[u8], inters: &[&[u8]]) -> Result<(), Error> {
    sign_at(leaf, inters, signed())
}

fn server(leaf: &[u8], inters: &[&[u8]]) -> Result<(), Error> {
    let anchors = [TrustAnchor::from_cert_der(ROOT).unwrap()];
    Verifier::new(&anchors)
        .verify_chain(&Cert::parse(leaf).unwrap(), inters, signed())
        .map(|_| ())
}

fn client(leaf: &[u8], inters: &[&[u8]]) -> Result<(), Error> {
    let anchors = [TrustAnchor::from_cert_der(ROOT).unwrap()];
    Verifier::new(&anchors)
        .verify_client_cert(&Cert::parse(leaf).unwrap(), inters, signed())
        .map(|_| ())
}

fn purposes(der: &[u8]) -> Option<Vec<&[u8]>> {
    Cert::parse(der)
        .unwrap()
        .extended_key_usage()
        .map(|e| ExtendedKeyUsage::from_der(e).unwrap().purposes().collect())
}

#[test]
fn the_fixtures_differ_only_where_described() {
    assert!(purposes(ROOT).is_none());
    assert!(purposes(INTER_NONE).is_none() && purposes(LEAF_NONE).is_none());
    let only = |der: &[u8], p: &[u8]| assert_eq!(purposes(der).unwrap(), [p]);
    only(INTER_ANY, oid::ANY_EXTENDED_KEY_USAGE);
    only(LEAF_ANY, oid::ANY_EXTENDED_KEY_USAGE);
    // the new constants equal the encodings OpenSSL wrote
    only(INTER_EMAIL, oid::KP_EMAIL_PROTECTION);
    only(LEAF_EMAIL, oid::KP_EMAIL_PROTECTION);
    only(LEAF_EXPIRED, oid::KP_EMAIL_PROTECTION);
    only(INTER_DOCSIGN, oid::KP_DOCUMENT_SIGNING);
    only(LEAF_DOCSIGN, oid::KP_DOCUMENT_SIGNING);
    only(INTER_ADOBE, oid::ADOBE_AUTHENTIC_DOCUMENTS_TRUST);
    only(LEAF_ADOBE, oid::ADOBE_AUTHENTIC_DOCUMENTS_TRUST);
    only(INTER_MS, oid::MS_KP_DOCUMENT_SIGNING);
    only(LEAF_MS, oid::MS_KP_DOCUMENT_SIGNING);
    only(INTER_SERVER, oid::KP_SERVER_AUTH);
    only(LEAF_SERVER, oid::KP_SERVER_AUTH);
    only(LEAF_CLIENT, oid::KP_CLIENT_AUTH);
    assert_eq!(
        purposes(LEAF_SERVER_EMAIL).unwrap(),
        [oid::KP_SERVER_AUTH, oid::KP_EMAIL_PROTECTION]
    );
    // id-kp-codeSigning, id-kp-timeStamping
    only(LEAF_CODE, &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x03]);
    only(
        LEAF_TIMESTAMP,
        &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x08],
    );
    let inters = INTERS.map(|d| Cert::parse(d).unwrap());
    assert!(
        inters
            .iter()
            .all(|c| c.subject() == inters[0].subject() && c.spki() == inters[0].spki())
    );
}

#[test]
fn end_entity_purposes_that_allow_document_signing() {
    for leaf in [
        LEAF_EMAIL,
        LEAF_DOCSIGN,
        LEAF_ADOBE,
        LEAF_MS,
        LEAF_ANY,
        LEAF_SERVER_EMAIL,
    ] {
        assert_eq!(sign(leaf, &[INTER_NONE]), Ok(()));
    }
    // no extended key usage: not restricted
    assert_eq!(sign(LEAF_NONE, &[INTER_NONE]), Ok(()));
}

#[test]
fn end_entity_purposes_that_do_not() {
    for leaf in [LEAF_SERVER, LEAF_CLIENT, LEAF_CODE, LEAF_TIMESTAMP] {
        assert_eq!(sign(leaf, &[INTER_NONE]), Err(Error::RequiredEkuNotFound));
    }
}

#[test]
fn intermediates_for_document_signing() {
    for inter in [
        INTER_NONE,
        INTER_ANY,
        INTER_EMAIL,
        INTER_DOCSIGN,
        INTER_ADOBE,
        INTER_MS,
    ] {
        assert_eq!(sign(LEAF_EMAIL, &[inter]), Ok(()));
        assert_eq!(sign(LEAF_NONE, &[inter]), Ok(()));
    }
    assert_eq!(
        sign(LEAF_EMAIL, &[INTER_SERVER]),
        Err(Error::RequiredEkuNotFound)
    );
    // a refused intermediate leaves the next candidate to be tried
    let anchors = [TrustAnchor::from_cert_der(ROOT).unwrap()];
    let leaf = Cert::parse(LEAF_EMAIL).unwrap();
    let path = Verifier::new(&anchors)
        .verify_document_signing_cert(&leaf, &[INTER_SERVER, INTER_NONE], signed())
        .unwrap();
    assert_eq!(path.end_entity(), leaf);
    assert_eq!(
        path.intermediates().map(|c| c.der()).collect::<Vec<_>>(),
        [INTER_NONE]
    );
}

// each entry point asks every intermediate with extended key usage for its
// own purpose, and lets an intermediate without the extension through
#[test]
fn intermediates_are_held_to_the_purpose_as_by_the_other_entry_points() {
    assert_eq!(server(LEAF_NONE, &[INTER_NONE]), Ok(()));
    assert_eq!(client(LEAF_NONE, &[INTER_NONE]), Ok(()));
    assert_eq!(server(LEAF_NONE, &[INTER_SERVER]), Ok(()));
    for inter in [INTER_ANY, INTER_EMAIL, INTER_DOCSIGN, INTER_ADOBE, INTER_MS] {
        assert_eq!(server(LEAF_NONE, &[inter]), Err(Error::RequiredEkuNotFound));
        assert_eq!(client(LEAF_NONE, &[inter]), Err(Error::RequiredEkuNotFound));
    }
    assert_eq!(
        client(LEAF_NONE, &[INTER_SERVER]),
        Err(Error::RequiredEkuNotFound)
    );
}

#[test]
fn the_other_entry_points_still_refuse_any_extended_key_usage() {
    for leaf in [LEAF_ANY, LEAF_EMAIL, LEAF_DOCSIGN, LEAF_ADOBE, LEAF_MS] {
        assert_eq!(server(leaf, &[INTER_NONE]), Err(Error::RequiredEkuNotFound));
        assert_eq!(client(leaf, &[INTER_NONE]), Err(Error::RequiredEkuNotFound));
    }
    assert_eq!(
        server(LEAF_SERVER, &[INTER_ANY]),
        Err(Error::RequiredEkuNotFound)
    );
    assert_eq!(
        client(LEAF_CLIENT, &[INTER_ANY]),
        Err(Error::RequiredEkuNotFound)
    );
}

#[test]
fn the_whole_path_is_checked_at_the_signing_time() {
    assert_eq!(sign_at(LEAF_EMAIL, &[INTER_NONE], signed()), Ok(()));
    // the leaf's notBefore and notAfter, both inclusive
    assert_eq!(
        sign_at(LEAF_EMAIL, &[INTER_NONE], at(b"20260101000000Z")),
        Ok(())
    );
    assert_eq!(
        sign_at(LEAF_EMAIL, &[INTER_NONE], at(b"20270101000000Z")),
        Ok(())
    );
    assert_eq!(
        sign_at(LEAF_EMAIL, &[INTER_NONE], at(b"20251231235959Z")),
        Err(Error::CertNotValidYet)
    );
    assert_eq!(
        sign_at(LEAF_EMAIL, &[INTER_NONE], at(b"20270101000001Z")),
        Err(Error::CertExpired)
    );
    // the intermediate's validity applies too: it starts in 2019
    assert_eq!(
        sign_at(LEAF_EXPIRED, &[INTER_NONE], at(b"20181231235959Z")),
        Err(Error::CertNotValidYet)
    );
}

#[test]
fn a_certificate_expired_now_passes_at_the_time_it_signed() {
    let leaf = Cert::parse(LEAF_EXPIRED).unwrap();
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let now = UnixTime::from_secs(secs);
    assert!(now > leaf.not_after(), "the leaf has expired by now");
    assert_eq!(
        sign_at(LEAF_EXPIRED, &[INTER_NONE], now),
        Err(Error::CertExpired)
    );
    assert_eq!(
        sign_at(LEAF_EXPIRED, &[INTER_NONE], at(b"20200601000000Z")),
        Ok(())
    );
    assert_eq!(
        sign_at(LEAF_EXPIRED, &[INTER_NONE], at(b"20210101000001Z")),
        Err(Error::CertExpired)
    );
}

#[test]
fn the_rest_is_checked_as_by_verify_chain() {
    assert_eq!(sign(LEAF_EMAIL, &[]), Err(Error::UnknownIssuer));
    let anchors = [TrustAnchor::from_cert_der(ROOT).unwrap()];
    let leaf = Cert::parse(LEAF_EMAIL).unwrap();
    assert_eq!(
        Verifier::new(&anchors)
            .with_budget(Budget::new(0, 100, 100))
            .verify_document_signing_cert(&leaf, &[INTER_NONE], signed())
            .map(|_| ()),
        Err(Error::MaximumSignatureChecksExceeded)
    );
}

#[test]
fn the_caller_reads_the_end_entity_key_usage_from_the_path() {
    let anchors = [TrustAnchor::from_cert_der(ROOT).unwrap()];
    let leaf = Cert::parse(LEAF_EMAIL).unwrap();
    let path = Verifier::new(&anchors)
        .verify_document_signing_cert(&leaf, &[INTER_NONE], signed())
        .unwrap();
    let ku = KeyUsage::from_der(path.end_entity().key_usage().unwrap()).unwrap();
    assert!(ku.digital_signature() && ku.is_set(KeyUsage::NON_REPUDIATION));
}
