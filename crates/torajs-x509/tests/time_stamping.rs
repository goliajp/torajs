//! Time-stamping paths, over the OpenSSL-made certificates in
//! `data/certs/timestamping` (see `gen.sh`): a P-256 root without extended
//! key usage, intermediates that share one subject and key and differ only
//! in extended key usage, and leaves likewise, differing in extended key
//! usage and whether that extension is critical, valid in 2026.

use torajs_x509::ext::ExtendedKeyUsage;
use torajs_x509::{Budget, Cert, Error, TrustAnchor, UnixTime, Verifier, oid};

const ROOT: &[u8] = include_bytes!("data/certs/timestamping/root.der");
const INTER_NONE: &[u8] = include_bytes!("data/certs/timestamping/inter_none.der");
const INTER_TS: &[u8] = include_bytes!("data/certs/timestamping/inter_ts.der");
const INTER_ANY: &[u8] = include_bytes!("data/certs/timestamping/inter_any.der");
const INTER_SERVER: &[u8] = include_bytes!("data/certs/timestamping/inter_server.der");
// critical, timeStamping only
const LEAF_OK: &[u8] = include_bytes!("data/certs/timestamping/leaf_ok.der");
// not critical, timeStamping only
const LEAF_NONCRIT: &[u8] = include_bytes!("data/certs/timestamping/leaf_noncrit.der");
// critical, timeStamping and serverAuth
const LEAF_EXTRA: &[u8] = include_bytes!("data/certs/timestamping/leaf_extra.der");
// not critical, timeStamping and serverAuth
const LEAF_EXTRA_NONCRIT: &[u8] = include_bytes!("data/certs/timestamping/leaf_extra_noncrit.der");
const LEAF_NONE: &[u8] = include_bytes!("data/certs/timestamping/leaf_none.der");
// critical, anyExtendedKeyUsage only
const LEAF_ANY: &[u8] = include_bytes!("data/certs/timestamping/leaf_any.der");
// critical, serverAuth only
const LEAF_SERVER: &[u8] = include_bytes!("data/certs/timestamping/leaf_server.der");

fn at(t: &[u8]) -> UnixTime {
    UnixTime::from_generalized_time(t).unwrap()
}

fn gen_time() -> UnixTime {
    at(b"20260601000000Z")
}

fn stamp_at(leaf: &[u8], inters: &[&[u8]], t: UnixTime) -> Result<(), Error> {
    let anchors = [TrustAnchor::from_cert_der(ROOT).unwrap()];
    Verifier::new(&anchors)
        .verify_time_stamping_cert(&Cert::parse(leaf).unwrap(), inters, t)
        .map(|_| ())
}

fn stamp(leaf: &[u8], inters: &[&[u8]]) -> Result<(), Error> {
    stamp_at(leaf, inters, gen_time())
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
    // the new constant equals the encoding OpenSSL wrote
    for der in [INTER_TS, LEAF_OK, LEAF_NONCRIT] {
        assert_eq!(purposes(der).unwrap(), [oid::KP_TIME_STAMPING]);
    }
    for der in [LEAF_EXTRA, LEAF_EXTRA_NONCRIT] {
        assert_eq!(
            purposes(der).unwrap(),
            [oid::KP_TIME_STAMPING, oid::KP_SERVER_AUTH]
        );
    }
    assert_eq!(purposes(INTER_ANY).unwrap(), [oid::ANY_EXTENDED_KEY_USAGE]);
    assert_eq!(purposes(LEAF_ANY).unwrap(), [oid::ANY_EXTENDED_KEY_USAGE]);
    assert_eq!(purposes(INTER_SERVER).unwrap(), [oid::KP_SERVER_AUTH]);
    assert_eq!(purposes(LEAF_SERVER).unwrap(), [oid::KP_SERVER_AUTH]);
    let inters = [INTER_NONE, INTER_TS, INTER_ANY, INTER_SERVER].map(|d| Cert::parse(d).unwrap());
    assert!(
        inters
            .iter()
            .all(|c| c.subject() == inters[0].subject() && c.spki() == inters[0].spki())
    );
}

#[test]
fn a_compliant_time_stamping_certificate() {
    assert_eq!(stamp(LEAF_OK, &[INTER_NONE]), Ok(()));
}

#[test]
fn the_end_entity_extended_key_usage_must_follow_rfc_3161() {
    assert_eq!(
        stamp(LEAF_NONCRIT, &[INTER_NONE]),
        Err(Error::EkuNotCritical)
    );
    assert_eq!(
        stamp(LEAF_EXTRA, &[INTER_NONE]),
        Err(Error::UnexpectedEkuPurpose)
    );
    // the purposes are judged before the critical flag
    assert_eq!(
        stamp(LEAF_EXTRA_NONCRIT, &[INTER_NONE]),
        Err(Error::UnexpectedEkuPurpose)
    );
    for leaf in [LEAF_NONE, LEAF_ANY, LEAF_SERVER] {
        assert_eq!(stamp(leaf, &[INTER_NONE]), Err(Error::RequiredEkuNotFound));
    }
}

#[test]
fn intermediates_for_time_stamping() {
    // an intermediate need not mark the extension critical
    assert_eq!(stamp(LEAF_OK, &[INTER_TS]), Ok(()));
    assert_eq!(
        stamp(LEAF_OK, &[INTER_ANY]),
        Err(Error::RequiredEkuNotFound)
    );
    assert_eq!(
        stamp(LEAF_OK, &[INTER_SERVER]),
        Err(Error::RequiredEkuNotFound)
    );
    // a refused intermediate leaves the next candidate to be tried
    let anchors = [TrustAnchor::from_cert_der(ROOT).unwrap()];
    let leaf = Cert::parse(LEAF_OK).unwrap();
    let path = Verifier::new(&anchors)
        .verify_time_stamping_cert(&leaf, &[INTER_ANY, INTER_SERVER, INTER_NONE], gen_time())
        .unwrap();
    assert_eq!(path.end_entity(), leaf);
    assert_eq!(
        path.intermediates().map(|c| c.der()).collect::<Vec<_>>(),
        [INTER_NONE]
    );
}

// a non-critical extension is reported only when nothing else is wrong
#[test]
fn eku_not_critical_comes_after_every_other_check() {
    // no issuer, and a signature that does not verify
    assert_eq!(stamp(LEAF_NONCRIT, &[]), Err(Error::UnknownIssuer));
    let mut forged = LEAF_NONCRIT.to_vec();
    *forged.last_mut().unwrap() ^= 1;
    assert_eq!(
        stamp(&forged, &[INTER_NONE]),
        Err(Error::InvalidSignatureForPublicKey)
    );
    assert_eq!(
        stamp_at(LEAF_NONCRIT, &[INTER_NONE], at(b"20270101000001Z")),
        Err(Error::CertExpired)
    );
    assert_eq!(
        stamp(LEAF_EXTRA_NONCRIT, &[INTER_NONE]),
        Err(Error::UnexpectedEkuPurpose)
    );
    for inter in [INTER_SERVER, INTER_ANY] {
        assert_eq!(
            stamp(LEAF_NONCRIT, &[inter]),
            Err(Error::RequiredEkuNotFound)
        );
    }
    let anchors = [TrustAnchor::from_cert_der(ROOT).unwrap()];
    let no_signatures = Verifier::new(&anchors).with_budget(Budget::new(0, 100, 100));
    let leaf = Cert::parse(LEAF_NONCRIT).unwrap();
    assert_eq!(
        no_signatures
            .verify_time_stamping_cert(&leaf, &[INTER_NONE], gen_time())
            .map(|_| ()),
        Err(Error::MaximumSignatureChecksExceeded)
    );
    // only the critical flag differs between these two leaves
    for inters in [&[INTER_NONE][..], &[INTER_TS]] {
        assert_eq!(stamp(LEAF_NONCRIT, inters), Err(Error::EkuNotCritical));
        assert_eq!(stamp(LEAF_OK, inters), Ok(()));
    }
}

#[test]
fn the_whole_path_is_checked_at_the_given_time() {
    assert_eq!(stamp_at(LEAF_OK, &[INTER_NONE], gen_time()), Ok(()));
    assert_eq!(
        stamp_at(LEAF_OK, &[INTER_NONE], at(b"20260101000000Z")),
        Ok(())
    );
    assert_eq!(
        stamp_at(LEAF_OK, &[INTER_NONE], at(b"20270101000000Z")),
        Ok(())
    );
    assert_eq!(
        stamp_at(LEAF_OK, &[INTER_NONE], at(b"20251231235959Z")),
        Err(Error::CertNotValidYet)
    );
    assert_eq!(
        stamp_at(LEAF_OK, &[INTER_NONE], at(b"20270101000001Z")),
        Err(Error::CertExpired)
    );
    assert_eq!(stamp(LEAF_OK, &[]), Err(Error::UnknownIssuer));
}

#[test]
fn the_other_entry_points_are_unchanged() {
    let anchors = [TrustAnchor::from_cert_der(ROOT).unwrap()];
    let verifier = Verifier::new(&anchors);
    let leaf = Cert::parse(LEAF_OK).unwrap();
    let inters: &[&[u8]] = &[INTER_NONE];
    assert_eq!(
        verifier.verify_chain(&leaf, inters, gen_time()).map(|_| ()),
        Err(Error::RequiredEkuNotFound)
    );
    assert_eq!(
        verifier
            .verify_client_cert(&leaf, inters, gen_time())
            .map(|_| ()),
        Err(Error::RequiredEkuNotFound)
    );
    assert_eq!(
        verifier
            .verify_document_signing_cert(&leaf, inters, gen_time())
            .map(|_| ()),
        Err(Error::RequiredEkuNotFound)
    );
    // a critical extended key usage is no obstacle elsewhere
    let server = Cert::parse(LEAF_SERVER).unwrap();
    assert!(verifier.verify_chain(&server, inters, gen_time()).is_ok());
}

#[test]
fn the_new_errors_display() {
    assert_eq!(
        Error::UnexpectedEkuPurpose.to_string(),
        "extended key usage lists an unexpected purpose"
    );
    assert_eq!(
        Error::EkuNotCritical.to_string(),
        "extended key usage extension is not critical"
    );
}
