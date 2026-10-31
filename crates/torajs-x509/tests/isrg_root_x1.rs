//! Walks the outer structure of a real certificate, ISRG Root X1 (SHA-256
//! fingerprint 96:BC:EC:06:26:49:76:F3:74:60:77:9A:CF:28:C5:A7:CF:E8:A3:C0:
//! AA:E1:1A:8F:FC:EE:05:C0:BD:DF:08:C6).

use torajs_x509::der::{Reader, Tag};
use torajs_x509::ext::{BasicConstraints, KeyUsage};
use torajs_x509::{Cert, Error, UnixTime, verify_signature};

const CERT: &[u8] = include_bytes!("data/isrg-root-x1.der");

// sha256WithRSAEncryption, 1.2.840.113549.1.1.11
const SHA256_WITH_RSA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b];

struct Outline<'a> {
    tbs: &'a [u8],
    version: u64,
    serial: &'a [u8],
    not_before: UnixTime,
    not_after: UnixTime,
    spki: &'a [u8],
    signature_algorithm: &'a [u8],
    signature: &'a [u8],
}

fn algorithm<'a>(r: &mut Reader<'a>) -> Result<&'a [u8], Error> {
    r.read_sequence(|r| {
        let oid = r.read_oid()?;
        r.read_null()?;
        Ok(oid)
    })
}

fn outline(cert: &[u8]) -> Result<Outline<'_>, Error> {
    Reader::read_all(cert, |r| {
        r.read_sequence(|r| {
            let (tbs_value, tbs) = r.read_encoded(Tag::SEQUENCE)?;
            let (version, serial, validity, spki) = Reader::read_all(tbs_value, |r| {
                let version = r.read_explicit(0, |r| r.read_u64())?;
                let serial = r.read_nonnegative_integer()?;
                assert_eq!(algorithm(r)?, SHA256_WITH_RSA);
                r.read(Tag::SEQUENCE)?; // issuer
                let validity = r.read_sequence(|r| Ok((r.read_time()?, r.read_time()?)))?;
                r.read(Tag::SEQUENCE)?; // subject
                let (_, spki) = r.read_encoded(Tag::SEQUENCE)?;
                assert!(r.read_optional(Tag::context_primitive(1))?.is_none());
                assert!(r.read_optional(Tag::context_primitive(2))?.is_none());
                assert!(
                    r.read_optional_explicit(3, |r| r.read(Tag::SEQUENCE))?
                        .is_some()
                );
                Ok((version, serial, validity, spki))
            })?;
            let before = r.remaining();
            assert_eq!(algorithm(r)?, SHA256_WITH_RSA);
            let signature_algorithm = &before[..before.len() - r.remaining().len()];
            let signature = r.read_bit_string_bytes()?;
            Ok(Outline {
                tbs,
                version,
                serial,
                not_before: validity.0,
                not_after: validity.1,
                spki,
                signature_algorithm,
                signature,
            })
        })
    })
}

#[test]
fn validity_matches_openssl() {
    // `openssl x509 -noout -dates`:
    //   notBefore=Jun  4 11:04:38 2015 GMT
    //   notAfter=Jun  4 11:04:38 2035 GMT
    let o = outline(CERT).unwrap();
    assert_eq!(o.not_before, UnixTime::from_secs(1_433_415_878));
    assert_eq!(o.not_after, UnixTime::from_secs(2_064_567_878));
}

#[test]
fn outer_structure() {
    let o = outline(CERT).unwrap();
    assert_eq!(CERT.len(), 1391);
    // tbsCertificate starts after the 4-byte outer header and spans 855 bytes
    assert_eq!(o.tbs, &CERT[4..4 + 855]);
    assert_eq!(o.version, 2);
    assert_eq!(
        o.serial,
        &[
            0x82, 0x10, 0xcf, 0xb0, 0xd2, 0x40, 0xe3, 0x59, 0x44, 0x63, 0xe0, 0xbb, 0x63, 0x82,
            0x8b, 0x00
        ]
    );
    assert_eq!(o.signature.len(), 512);
}

#[test]
fn truncated_or_extended_certificate_is_rejected() {
    assert_eq!(outline(&CERT[..CERT.len() - 1]).err(), Some(Error::BadDer));
    let mut extended = CERT.to_vec();
    extended.push(0);
    assert_eq!(outline(&extended).err(), Some(Error::TrailingData));
}

#[test]
fn self_signature_verifies() {
    let o = outline(CERT).unwrap();
    assert_eq!(
        verify_signature(o.signature_algorithm, o.spki, o.tbs, o.signature),
        Ok(())
    );
    let mut tbs = o.tbs.to_vec();
    tbs[100] ^= 1;
    assert_eq!(
        verify_signature(o.signature_algorithm, o.spki, &tbs, o.signature),
        Err(Error::InvalidSignatureForPublicKey)
    );
}

#[test]
fn cert_parse_matches_the_walk() {
    // offsets from `openssl asn1parse -inform DER -in isrg-root-x1.der -i`
    let c = Cert::parse(CERT).unwrap();
    let o = outline(CERT).unwrap();
    assert_eq!(c.tbs(), o.tbs);
    assert_eq!(c.tbs(), &CERT[4..859]);
    // the INTEGER contents keep the sign octet that the walk strips
    assert_eq!(c.serial()[0], 0);
    assert_eq!(&c.serial()[1..], o.serial);
    assert_eq!(c.signature_algorithm(), &CERT[32..47]);
    assert_eq!(c.signature_algorithm(), &CERT[859..874]);
    assert_eq!(c.issuer(), &CERT[47..128]);
    assert_eq!(c.subject(), &CERT[160..241]);
    assert_eq!((c.not_before(), c.not_after()), (o.not_before, o.not_after));
    assert_eq!(c.spki(), o.spki);
    assert_eq!(c.spki(), &CERT[241..791]);
    assert_eq!(c.signature(), o.signature);
    // `openssl x509 -noout -ext keyUsage,basicConstraints`:
    //   X509v3 Key Usage: critical
    //       Certificate Sign, CRL Sign
    //   X509v3 Basic Constraints: critical
    //       CA:TRUE
    assert_eq!(c.key_usage(), Some(&CERT[807..811]));
    let ku = KeyUsage::from_der(c.key_usage().unwrap()).unwrap();
    assert!(ku.key_cert_sign() && ku.is_set(6) && !ku.digital_signature());
    assert_eq!(c.basic_constraints(), Some(&CERT[823..828]));
    let bc = BasicConstraints::from_der(c.basic_constraints().unwrap()).unwrap();
    assert!(bc.is_ca());
    assert_eq!(bc.path_len_constraint(), None);
    // the subject key identifier is non-critical and dropped
    assert_eq!(c.extended_key_usage(), None);
    assert_eq!(c.subject_alt_name(), None);
    assert_eq!(c.name_constraints(), None);
    assert_eq!(
        verify_signature(c.signature_algorithm(), c.spki(), c.tbs(), c.signature()),
        Ok(())
    );
}
