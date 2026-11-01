//! The path `Verifier` returns, over the OpenSSL-made root, intermediate
//! and leaf in `data/certs`, and the auto traits of the public types.

use torajs_x509::der::{BitString, Reader, Tag};
use torajs_x509::ext::{BasicConstraints, ExtendedKeyUsage, KeyUsage, Purposes};
use torajs_x509::{
    Budget, Cert, DnsName, Error, Intermediates, NameConstraints, ServerName, TrustAnchor,
    UnixTime, VerifiedPath, Verifier,
};

const ROOT: &[u8] = include_bytes!("data/certs/root.der");
const INTER: &[u8] = include_bytes!("data/certs/inter.der");
const LEAF: &[u8] = include_bytes!("data/certs/leaf.der");
const CLIENT: &[u8] = include_bytes!("data/certs/client.der");

fn mid_2026() -> UnixTime {
    UnixTime::from_generalized_time(b"20260601000000Z").unwrap()
}

#[test]
fn path_through_the_intermediate() {
    let anchors = [TrustAnchor::from_cert_der(ROOT).unwrap()];
    let leaf = Cert::parse(LEAF).unwrap();
    let inter = Cert::parse(INTER).unwrap();
    let inters: [&[u8]; 3] = [CLIENT, INTER, INTER];
    let path = Verifier::new(&anchors)
        .verify_chain(&leaf, &inters, mid_2026())
        .unwrap();
    assert_eq!(path.end_entity(), leaf);
    assert_eq!(path.intermediates().len(), 1);
    assert_eq!(path.intermediates().collect::<Vec<_>>(), [inter]);
    assert_eq!(path.intermediates().next_back(), Some(inter));
    assert!(core::ptr::eq(path.anchor(), &anchors[0]));
    // the server name check returns the same path
    let name = ServerName::try_from("leaf.example.com").unwrap();
    let named = Verifier::new(&anchors)
        .verify_server_cert(&leaf, &inters, &name, mid_2026())
        .unwrap();
    assert_eq!(named, path);
}

#[test]
fn anchor_signs_the_end_entity() {
    let anchors = [TrustAnchor::from_cert_der(ROOT).unwrap()];
    let inter = Cert::parse(INTER).unwrap();
    let path = Verifier::new(&anchors)
        .verify_chain(&inter, &[LEAF], mid_2026())
        .unwrap();
    assert_eq!(path.end_entity(), inter);
    let mut rest = path.intermediates();
    assert_eq!((rest.len(), rest.next(), rest.next()), (0, None, None));
}

#[test]
fn public_types_are_send_and_sync() {
    fn check<T: Send + Sync>() {}
    check::<BitString<'_>>();
    check::<Reader<'_>>();
    check::<Tag>();
    check::<BasicConstraints>();
    check::<ExtendedKeyUsage<'_>>();
    check::<KeyUsage>();
    check::<Purposes<'_>>();
    check::<Budget>();
    check::<Cert<'_>>();
    check::<DnsName<'_>>();
    check::<Error>();
    check::<Intermediates<'_, '_>>();
    check::<NameConstraints<'_>>();
    check::<ServerName<'_>>();
    check::<TrustAnchor<'_>>();
    check::<UnixTime>();
    check::<VerifiedPath<'_, '_>>();
    check::<Verifier<'_>>();
}
