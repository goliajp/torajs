//! `Cert::parse` over certificates assembled from the fields of
//! `data/certs/leaf.der`, for shapes OpenSSL will not write.

mod built;

use built::{V3, ext, tlv};
use torajs_x509::{Cert, Error};

const ID_CE_SKI: &[u8] = &[0x55, 0x1d, 0x0e];
const ID_PE_AIA: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x01, 0x01];
const PRIVATE: &[u8] = &[0x2b, 0x06, 0x01, 0x04, 0x01, 0x83, 0xb2, 0x03, 0x01];

fn build(version: &[u8], between: &[u8], exts: Option<&[u8]>) -> Vec<u8> {
    built::build(version, between, exts, b"270101000000Z")
}

fn with_exts(exts: &[Vec<u8>]) -> Result<(), Error> {
    Cert::parse(&build(V3, &[], Some(&exts.concat()))).map(|_| ())
}

#[test]
fn the_assembled_leaf_parses() {
    let der = build(V3, &[], Some(&ext(ID_CE_SKI, &[], &[0x04, 0x01, 0xaa])));
    let c = Cert::parse(&der).unwrap();
    assert_eq!(c.subject(), built::leaf().subject());
    assert_eq!(c.key_usage(), None);
}

#[test]
fn versions() {
    assert_eq!(
        Cert::parse(&build(&[], &[], None)),
        Err(Error::UnsupportedCertVersion)
    );
    for v in [0, 1, 3] {
        let explicit = [0xa0, 0x03, 0x02, 0x01, v];
        assert_eq!(
            Cert::parse(&build(&explicit, &[], None)),
            Err(Error::UnsupportedCertVersion)
        );
    }
    assert!(Cert::parse(&build(V3, &[], None)).is_ok());
}

#[test]
fn unique_identifiers_are_skipped() {
    let issuer_uid = tlv(0x81, &[0x00, 0x01]);
    let subject_uid = tlv(0x82, &[0x00, 0x02]);
    let both = [issuer_uid.as_slice(), &subject_uid].concat();
    for between in [&issuer_uid, &subject_uid, &both] {
        let ku = ext(&[0x55, 0x1d, 0x0f], &[], &[0x03, 0x02, 0x07, 0x80]);
        let der = build(V3, between, Some(&ku));
        let c = Cert::parse(&der).unwrap();
        assert!(c.key_usage().is_some());
    }
    // out of order: subjectUniqueID before issuerUniqueID
    let swapped = [subject_uid.as_slice(), &issuer_uid].concat();
    assert_eq!(
        Cert::parse(&build(V3, &swapped, None)),
        Err(Error::TrailingData)
    );
}

#[test]
fn an_empty_extension_list_is_accepted() {
    let der = build(V3, &[], Some(&[]));
    let c = Cert::parse(&der).unwrap();
    assert_eq!(c.extended_key_usage(), None);
}

#[test]
fn critical_written_out() {
    // FALSE written out is accepted; a critical TRUE on an unknown
    // extension is refused; a BER boolean is malformed
    let value = [0x05, 0x00];
    assert_eq!(
        with_exts(&[ext(PRIVATE, &[0x01, 0x01, 0x00], &value)]),
        Ok(())
    );
    assert_eq!(
        with_exts(&[ext(PRIVATE, &[0x01, 0x01, 0xff], &value)]),
        Err(Error::UnsupportedCriticalExtension)
    );
    assert_eq!(
        with_exts(&[ext(PRIVATE, &[0x01, 0x01, 0x01], &value)]),
        Err(Error::BadDer)
    );
}

#[test]
fn repeated_extensions() {
    let ski = ext(ID_CE_SKI, &[], &[0x04, 0x01, 0xaa]);
    let aia = ext(ID_PE_AIA, &[], &[0x30, 0x00]);
    // id-ce 100 and id-pe 100: last arcs past 63 still get a slot
    let ce100 = ext(&[0x55, 0x1d, 100], &[], &[0x05, 0x00]);
    let pe100 = ext(
        &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x01, 100],
        &[],
        &[0x05, 0x00],
    );
    let private = ext(PRIVATE, &[], &[0x05, 0x00]);
    for e in [&ski, &aia, &ce100, &pe100] {
        assert_eq!(with_exts(std::slice::from_ref(e)), Ok(()));
        assert_eq!(
            with_exts(&[e.clone(), private.clone(), e.clone()]),
            Err(Error::MalformedExtensions)
        );
    }
    // the same last arc under id-ce and id-pe is two extensions
    let pe14 = ext(
        &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x01, 0x0e],
        &[],
        &[0x05, 0x00],
    );
    assert_eq!(with_exts(&[ski.clone(), pe14]), Ok(()));
    // ignored extensions outside id-ce and id-pe are not compared
    assert_eq!(with_exts(&[private.clone(), private]), Ok(()));
}
