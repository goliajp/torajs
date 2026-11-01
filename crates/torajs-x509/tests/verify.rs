//! Path validation over the OpenSSL-made root, intermediate and leaves in
//! `data/certs` (see `gen.sh`): a P-256 root (pathlen 1), an intermediate
//! (pathlen 0, serverAuth) and leaves valid in 2026.

use torajs_x509::{
    Budget, Cert, Error, MAX_PATH_INTERMEDIATES, ServerName, TrustAnchor, UnixTime, Verifier,
};

const ROOT: &[u8] = include_bytes!("data/certs/root.der");
const INTER: &[u8] = include_bytes!("data/certs/inter.der");
const LEAF: &[u8] = include_bytes!("data/certs/leaf.der");
const CLIENT: &[u8] = include_bytes!("data/certs/client.der");
const CRIT_UNKNOWN: &[u8] = include_bytes!("data/certs/crit_unknown.der");

fn at(time: &[u8]) -> UnixTime {
    UnixTime::from_generalized_time(time).unwrap()
}

fn mid_2026() -> UnixTime {
    at(b"20260601000000Z")
}

fn root() -> TrustAnchor<'static> {
    TrustAnchor::from_cert_der(ROOT).unwrap()
}

fn chain(
    verifier: &Verifier<'_>,
    leaf: &[u8],
    inters: &[&[u8]],
    now: UnixTime,
) -> Result<(), Error> {
    verifier
        .verify_chain(&Cert::parse(leaf).unwrap(), inters, now)
        .map(|_| ())
}

#[test]
fn anchor_takes_subject_key_and_constraints() {
    let cert = Cert::parse(ROOT).unwrap();
    let anchor = root();
    assert_eq!(anchor.subject(), cert.subject());
    assert_eq!(anchor.spki(), cert.spki());
    assert_eq!(anchor.name_constraints(), None);
    assert_eq!(anchor.not_after(), Some(cert.not_after()));
    let parts = TrustAnchor::new(cert.subject(), cert.spki(), None);
    assert_eq!(parts.not_after(), None);
    assert_eq!(parts.subject(), anchor.subject());
    // unknown critical extensions are refused in a certificate, ignored in an anchor
    assert_eq!(
        Cert::parse(CRIT_UNKNOWN),
        Err(Error::UnsupportedCriticalExtension)
    );
    let anchor = TrustAnchor::from_cert_der(CRIT_UNKNOWN).unwrap();
    assert_eq!(anchor.subject(), Cert::parse(LEAF).unwrap().subject());
    assert_eq!(
        TrustAnchor::from_cert_der(&ROOT[..ROOT.len() - 1]),
        Err(Error::BadDer)
    );
}

#[test]
fn valid_chain_and_name() {
    let anchors = [root()];
    let v = Verifier::new(&anchors);
    let leaf = Cert::parse(LEAF).unwrap();
    let ok = ServerName::try_from("leaf.example.com").unwrap();
    let other = ServerName::try_from("other.example.com").unwrap();
    assert_eq!(
        v.verify_server_cert(&leaf, &[INTER], &ok, mid_2026())
            .map(|_| ()),
        Ok(())
    );
    assert_eq!(
        v.verify_server_cert(&leaf, &[INTER], &other, mid_2026())
            .map(|_| ()),
        Err(Error::CertNotValidForName)
    );
    // the chain is checked before the name
    assert_eq!(
        v.verify_server_cert(&leaf, &[], &other, mid_2026())
            .map(|_| ()),
        Err(Error::UnknownIssuer)
    );
}

#[test]
fn intermediates_in_any_order_with_extras() {
    let anchors = [root()];
    let v = Verifier::new(&anchors);
    let junk: &[u8] = &[0x30, 0x03, 0x02, 0x01, 0x00];
    let inters: [&[u8]; 5] = [junk, LEAF, CLIENT, INTER, INTER];
    assert_eq!(chain(&v, LEAF, &inters, mid_2026()), Ok(()));
    // with no valid path, a malformed candidate's parse error is reported
    let parse = Cert::parse(junk).map(|_| ());
    assert!(parse.is_err());
    assert_eq!(chain(&v, LEAF, &[junk], mid_2026()), parse);
    // a refusal met first is kept: an anchor with the root's name and the
    // wrong key refuses the intermediate before the malformed entry is read
    let inter = Cert::parse(INTER).unwrap();
    let wrong = [TrustAnchor::new(inter.issuer(), inter.spki(), None)];
    assert_eq!(
        chain(&Verifier::new(&wrong), LEAF, &[INTER, junk], mid_2026()),
        Err(Error::InvalidSignatureForPublicKey)
    );
}

#[test]
fn ca_certificate_as_end_entity() {
    // the intermediate has cA and keyCertSign; as a leaf it is accepted,
    // as BoringSSL and Go accept it
    let anchors = [root()];
    assert_eq!(
        chain(&Verifier::new(&anchors), INTER, &[], mid_2026()),
        Ok(())
    );
}

#[test]
fn unknown_issuer() {
    let anchors = [root()];
    assert_eq!(
        chain(&Verifier::new(&anchors), LEAF, &[], mid_2026()),
        Err(Error::UnknownIssuer)
    );
    assert_eq!(
        chain(&Verifier::new(&[]), LEAF, &[INTER], mid_2026()),
        Err(Error::UnknownIssuer)
    );
}

#[test]
fn validity_periods() {
    let anchors = [root()];
    let v = Verifier::new(&anchors);
    assert_eq!(chain(&v, LEAF, &[INTER], at(b"20260101000000Z")), Ok(()));
    assert_eq!(chain(&v, LEAF, &[INTER], at(b"20270101000000Z")), Ok(()));
    assert_eq!(
        chain(&v, LEAF, &[INTER], at(b"20251231235959Z")),
        Err(Error::CertNotValidYet)
    );
    assert_eq!(
        chain(&v, LEAF, &[INTER], at(b"20270101000001Z")),
        Err(Error::CertExpired)
    );
}

#[test]
fn leaf_needs_server_auth_when_eku_present() {
    let anchors = [root()];
    let v = Verifier::new(&anchors);
    assert_eq!(
        chain(&v, CLIENT, &[INTER], mid_2026()),
        Err(Error::RequiredEkuNotFound)
    );
}

#[test]
fn anchor_also_sent_as_intermediate() {
    // a peer may send the root too; it is never needed, since the anchor
    // of the same name is tried first
    let anchors = [root()];
    let v = Verifier::new(&anchors);
    assert_eq!(chain(&v, LEAF, &[ROOT, INTER, ROOT], mid_2026()), Ok(()));
}

#[test]
fn anchor_key_must_verify() {
    let inter = Cert::parse(INTER).unwrap();
    let anchors = [TrustAnchor::new(
        Cert::parse(ROOT).unwrap().subject(),
        inter.spki(),
        None,
    )];
    let v = Verifier::new(&anchors);
    assert_eq!(
        chain(&v, LEAF, &[INTER], mid_2026()),
        Err(Error::InvalidSignatureForPublicKey)
    );
}

#[test]
fn depth_limits() {
    let anchors = [root()];
    let v = Verifier::new(&anchors);
    assert_eq!(
        chain(&v.with_max_depth(0), LEAF, &[INTER], mid_2026()),
        Err(Error::MaximumPathDepthExceeded)
    );
    assert_eq!(
        chain(&v.with_max_depth(1), LEAF, &[INTER], mid_2026()),
        Ok(())
    );
    assert_eq!(MAX_PATH_INTERMEDIATES, 8);
}

#[test]
fn budget_limits() {
    let anchors = [root()];
    let v = Verifier::new(&anchors);
    let with = |b: Budget| chain(&v.with_budget(b), LEAF, &[INTER], mid_2026());
    assert_eq!(Budget::default(), Budget::new(100, 200_000, 250_000));
    // two signatures and two building steps: leaf by intermediate, intermediate by root
    assert_eq!(with(Budget::new(2, 2, 0)), Ok(()));
    assert_eq!(
        with(Budget::new(1, 2, 0)),
        Err(Error::MaximumSignatureChecksExceeded)
    );
    assert_eq!(
        with(Budget::new(2, 1, 0)),
        Err(Error::MaximumPathBuildCallsExceeded)
    );
}

// NameConstraints { permittedSubtrees [0] { GeneralSubtree { dNSName base } } }
fn permitted_dns(base: &[u8]) -> Vec<u8> {
    let len = |n: usize| u8::try_from(n).unwrap();
    let mut subtree = vec![0x82, len(base.len())];
    subtree.extend_from_slice(base);
    let mut seq = vec![0x30, len(subtree.len())];
    seq.extend_from_slice(&subtree);
    let mut tagged = vec![0xa0, len(seq.len())];
    tagged.extend_from_slice(&seq);
    let mut out = vec![0x30, len(tagged.len())];
    out.extend_from_slice(&tagged);
    out
}

#[test]
fn anchor_name_constraints_apply_to_the_path() {
    let cert = Cert::parse(ROOT).unwrap();
    let check = |nc: &[u8]| {
        let anchors = [TrustAnchor::new(cert.subject(), cert.spki(), Some(nc))];
        chain(&Verifier::new(&anchors), LEAF, &[INTER], mid_2026())
    };
    assert_eq!(check(&permitted_dns(b"example.com")), Ok(()));
    assert_eq!(
        check(&permitted_dns(b"example.org")),
        Err(Error::NameConstraintViolation)
    );
    assert_eq!(check(&[0x30, 0x00]), Err(Error::MalformedNameConstraint));
    let nc = permitted_dns(b"example.com");
    let anchors = [TrustAnchor::new(cert.subject(), cert.spki(), Some(&nc))];
    let v = Verifier::new(&anchors).with_budget(Budget::new(100, 100, 0));
    assert_eq!(
        chain(&v, LEAF, &[INTER], mid_2026()),
        Err(Error::MaximumNameConstraintComparisonsExceeded)
    );
}
