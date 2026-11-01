//! `Cert::parse` over certificates assembled from the fields of
//! `data/certs/leaf.der`, for shapes OpenSSL will not write. Parsing does
//! not check the signature, so the leaf's own signature is reused.

use torajs_x509::{Cert, Error};

const LEAF: &[u8] = include_bytes!("data/certs/leaf.der");

const V3: &[u8] = &[0xa0, 0x03, 0x02, 0x01, 0x02];
const ID_CE_SKI: &[u8] = &[0x55, 0x1d, 0x0e];
const ID_PE_AIA: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x01, 0x01];
const PRIVATE: &[u8] = &[0x2b, 0x06, 0x01, 0x04, 0x01, 0x83, 0xb2, 0x03, 0x01];

fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let n = content.len();
    if n < 0x80 {
        out.push(u8::try_from(n).unwrap());
    } else if n < 0x100 {
        out.extend_from_slice(&[0x81, u8::try_from(n).unwrap()]);
    } else {
        out.push(0x82);
        out.extend_from_slice(&u16::try_from(n).unwrap().to_be_bytes());
    }
    out.extend_from_slice(content);
    out
}

// Extension ::= SEQUENCE { extnID, critical BOOLEAN DEFAULT FALSE, extnValue }
fn ext(id: &[u8], critical: &[u8], value: &[u8]) -> Vec<u8> {
    let mut body = tlv(0x06, id);
    body.extend_from_slice(critical);
    body.extend_from_slice(&tlv(0x04, value));
    tlv(0x30, &body)
}

// the leaf's fields around `version`, `between` (after the key, where the
// unique identifiers go) and `exts` (the contents of the [3] wrapper, or
// no wrapper at all for None)
fn build(version: &[u8], between: &[u8], exts: Option<&[u8]>) -> Vec<u8> {
    let leaf = Cert::parse(LEAF).unwrap();
    let mut tbs = version.to_vec();
    tbs.extend_from_slice(&tlv(0x02, leaf.serial()));
    tbs.extend_from_slice(leaf.signature_algorithm());
    tbs.extend_from_slice(leaf.issuer());
    let mut validity = tlv(0x17, b"260101000000Z");
    validity.extend_from_slice(&tlv(0x17, b"270101000000Z"));
    tbs.extend_from_slice(&tlv(0x30, &validity));
    tbs.extend_from_slice(leaf.subject());
    tbs.extend_from_slice(leaf.spki());
    tbs.extend_from_slice(between);
    if let Some(exts) = exts {
        tbs.extend_from_slice(&tlv(0xa3, &tlv(0x30, exts)));
    }
    let mut cert = tlv(0x30, &tbs);
    cert.extend_from_slice(leaf.signature_algorithm());
    let mut sig = vec![0];
    sig.extend_from_slice(leaf.signature());
    cert.extend_from_slice(&tlv(0x03, &sig));
    tlv(0x30, &cert)
}

fn with_exts(exts: &[Vec<u8>]) -> Result<(), Error> {
    Cert::parse(&build(V3, &[], Some(&exts.concat()))).map(|_| ())
}

#[test]
fn the_assembled_leaf_parses() {
    let der = build(V3, &[], Some(&ext(ID_CE_SKI, &[], &[0x04, 0x01, 0xaa])));
    let c = Cert::parse(&der).unwrap();
    assert_eq!(c.subject(), Cert::parse(LEAF).unwrap().subject());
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
