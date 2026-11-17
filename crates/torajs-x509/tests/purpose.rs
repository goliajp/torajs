//! Extended key usage by purpose, over the OpenSSL-made certificates in
//! `data/certs/purpose` (see `gen.sh`): a P-256 root without extended key
//! usage, four intermediates that share one subject and key and differ only
//! in extended key usage (none, clientAuth, serverAuth,
//! anyExtendedKeyUsage), and five leaves likewise (none, clientAuth,
//! serverAuth, both, anyExtendedKeyUsage), valid in 2026.

use torajs_x509::ext::ExtendedKeyUsage;
use torajs_x509::{Cert, Error, TrustAnchor, UnixTime, Verifier, oid};

const ROOT: &[u8] = include_bytes!("data/certs/purpose/root.der");
const INTER_NONE: &[u8] = include_bytes!("data/certs/purpose/inter_none.der");
const INTER_CLIENT: &[u8] = include_bytes!("data/certs/purpose/inter_client.der");
const INTER_SERVER: &[u8] = include_bytes!("data/certs/purpose/inter_server.der");
const INTER_ANY: &[u8] = include_bytes!("data/certs/purpose/inter_any.der");
const LEAF_NONE: &[u8] = include_bytes!("data/certs/purpose/leaf_none.der");
const LEAF_CLIENT: &[u8] = include_bytes!("data/certs/purpose/leaf_client.der");
const LEAF_SERVER: &[u8] = include_bytes!("data/certs/purpose/leaf_server.der");
const LEAF_BOTH: &[u8] = include_bytes!("data/certs/purpose/leaf_both.der");
const LEAF_ANY: &[u8] = include_bytes!("data/certs/purpose/leaf_any.der");

// the certificates of the older set: a leaf listing clientAuth only, under
// an intermediate listing serverAuth only
const OLD_ROOT: &[u8] = include_bytes!("data/certs/root.der");
const OLD_INTER: &[u8] = include_bytes!("data/certs/inter.der");
const OLD_CLIENT: &[u8] = include_bytes!("data/certs/client.der");

fn now() -> UnixTime {
    UnixTime::from_generalized_time(b"20260601000000Z").unwrap()
}

fn client(anchor: &[u8], leaf: &[u8], inters: &[&[u8]]) -> Result<(), Error> {
    let anchors = [TrustAnchor::from_cert_der(anchor).unwrap()];
    Verifier::new(&anchors)
        .verify_client_cert(&Cert::parse(leaf).unwrap(), inters, now())
        .map(|_| ())
}

fn server(anchor: &[u8], leaf: &[u8], inters: &[&[u8]]) -> Result<(), Error> {
    let anchors = [TrustAnchor::from_cert_der(anchor).unwrap()];
    Verifier::new(&anchors)
        .verify_chain(&Cert::parse(leaf).unwrap(), inters, now())
        .map(|_| ())
}

fn eku(der: &[u8]) -> Option<ExtendedKeyUsage<'_>> {
    Cert::parse(der)
        .unwrap()
        .extended_key_usage()
        .map(|e| ExtendedKeyUsage::from_der(e).unwrap())
}

#[test]
fn the_fixtures_differ_only_where_described() {
    let lists = |der: &[u8], p: &[u8]| eku(der).unwrap().contains(p);
    assert!(eku(ROOT).is_none() && eku(INTER_NONE).is_none() && eku(LEAF_NONE).is_none());
    assert!(lists(INTER_CLIENT, oid::KP_CLIENT_AUTH));
    assert!(!lists(INTER_SERVER, oid::KP_CLIENT_AUTH));
    assert!(lists(INTER_ANY, oid::ANY_EXTENDED_KEY_USAGE));
    assert!(lists(LEAF_BOTH, oid::KP_CLIENT_AUTH) && lists(LEAF_BOTH, oid::KP_SERVER_AUTH));
    assert!(!lists(LEAF_ANY, oid::KP_CLIENT_AUTH) && !lists(LEAF_ANY, oid::KP_SERVER_AUTH));
    assert_eq!(
        oid::KP_CLIENT_AUTH,
        [0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x02]
    );
    let inters =
        [INTER_NONE, INTER_CLIENT, INTER_SERVER, INTER_ANY].map(|d| Cert::parse(d).unwrap());
    assert!(
        inters
            .iter()
            .all(|c| c.subject() == inters[0].subject() && c.spki() == inters[0].spki())
    );
}

#[test]
fn end_entity_for_client_authentication() {
    assert_eq!(client(ROOT, LEAF_CLIENT, &[INTER_NONE]), Ok(()));
    assert_eq!(client(ROOT, LEAF_BOTH, &[INTER_NONE]), Ok(()));
    // no extended key usage: not restricted
    assert_eq!(client(ROOT, LEAF_NONE, &[INTER_NONE]), Ok(()));
    assert_eq!(
        client(ROOT, LEAF_SERVER, &[INTER_NONE]),
        Err(Error::RequiredEkuNotFound)
    );
    // anyExtendedKeyUsage does not stand in for clientAuth
    assert_eq!(
        client(ROOT, LEAF_ANY, &[INTER_NONE]),
        Err(Error::RequiredEkuNotFound)
    );
}

#[test]
fn end_entity_for_server_authentication_unchanged() {
    assert_eq!(server(ROOT, LEAF_SERVER, &[INTER_NONE]), Ok(()));
    assert_eq!(server(ROOT, LEAF_BOTH, &[INTER_NONE]), Ok(()));
    assert_eq!(server(ROOT, LEAF_NONE, &[INTER_NONE]), Ok(()));
    assert_eq!(
        server(ROOT, LEAF_CLIENT, &[INTER_NONE]),
        Err(Error::RequiredEkuNotFound)
    );
    assert_eq!(
        server(ROOT, LEAF_ANY, &[INTER_NONE]),
        Err(Error::RequiredEkuNotFound)
    );
}

#[test]
fn intermediates_for_client_authentication() {
    assert_eq!(client(ROOT, LEAF_CLIENT, &[INTER_CLIENT]), Ok(()));
    assert_eq!(client(ROOT, LEAF_NONE, &[INTER_CLIENT]), Ok(()));
    assert_eq!(
        client(ROOT, LEAF_CLIENT, &[INTER_SERVER]),
        Err(Error::RequiredEkuNotFound)
    );
    assert_eq!(
        client(ROOT, LEAF_CLIENT, &[INTER_ANY]),
        Err(Error::RequiredEkuNotFound)
    );
    // a refused intermediate leaves the next candidate to be tried
    assert_eq!(
        client(ROOT, LEAF_CLIENT, &[INTER_SERVER, INTER_ANY, INTER_CLIENT]),
        Ok(())
    );
    // the older set: the leaf lists clientAuth, its intermediate serverAuth only
    assert_eq!(
        client(OLD_ROOT, OLD_CLIENT, &[OLD_INTER]),
        Err(Error::RequiredEkuNotFound)
    );
}

#[test]
fn intermediates_for_server_authentication_unchanged() {
    assert_eq!(server(ROOT, LEAF_SERVER, &[INTER_SERVER]), Ok(()));
    assert_eq!(
        server(ROOT, LEAF_SERVER, &[INTER_CLIENT]),
        Err(Error::RequiredEkuNotFound)
    );
    assert_eq!(
        server(ROOT, LEAF_SERVER, &[INTER_ANY]),
        Err(Error::RequiredEkuNotFound)
    );
}

#[test]
fn client_paths_check_the_rest_as_server_paths_do() {
    assert_eq!(client(ROOT, LEAF_CLIENT, &[]), Err(Error::UnknownIssuer));
    let late = UnixTime::from_generalized_time(b"20270101000001Z").unwrap();
    let anchors = [TrustAnchor::from_cert_der(ROOT).unwrap()];
    let leaf = Cert::parse(LEAF_CLIENT).unwrap();
    assert_eq!(
        Verifier::new(&anchors)
            .verify_client_cert(&leaf, &[INTER_NONE], late)
            .map(|_| ()),
        Err(Error::CertExpired)
    );
    let path = Verifier::new(&anchors)
        .verify_client_cert(&leaf, &[INTER_SERVER, INTER_NONE], now())
        .unwrap();
    assert_eq!(path.end_entity(), leaf);
    assert_eq!(
        path.intermediates().map(|c| c.der()).collect::<Vec<_>>(),
        [INTER_NONE]
    );
}
