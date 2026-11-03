//! `Cert::parse` over certificates made with OpenSSL 4.1.0.
//!
//! `tests/data/certs/` is made by `tests/data/certs/gen.sh` from the
//! extension file `ext.cnf` (root, intermediate, leaf and the leaf
//! variants, all P-256) and, for the two certificates `openssl x509` will
//! not write (`dup.der`, extended key usage twice; `alg_mismatch.der`,
//! ecdsa-with-SHA256 inside `tbsCertificate` and ecdsa-with-SHA384
//! outside), the `openssl asn1parse -genconf` description `tbs.cnf`.
//! OpenSSL itself refuses to decode `dup.der`. The keys are not kept, so
//! regenerating gives other bytes.

use torajs_x509::ext::{BasicConstraints, ExtendedKeyUsage, KeyUsage};
use torajs_x509::{Cert, Error, UnixTime, oid, verify_signature};

macro_rules! cert {
    ($name:literal) => {
        include_bytes!(concat!("data/certs/", $name, ".der")).as_slice()
    };
}

const ROOT: &[u8] = cert!("root");
const INTER: &[u8] = cert!("inter");
const LEAF: &[u8] = cert!("leaf");

const JAN_2026: UnixTime = UnixTime::from_secs(1_767_225_600);
const JAN_2027: UnixTime = UnixTime::from_secs(1_798_761_600);
const JAN_2036: UnixTime = UnixTime::from_secs(2_082_758_400);
const JAN_2051: UnixTime = UnixTime::from_secs(2_556_144_000);

// Name ::= SEQUENCE { SET { SEQUENCE { commonName, UTF8String } } }
fn name(cn: &str) -> Vec<u8> {
    let n = u8::try_from(cn.len()).unwrap();
    let mut der = vec![0x30, n + 11, 0x31, n + 9, 0x30, n + 7];
    der.extend_from_slice(&[0x06, 0x03, 0x55, 0x04, 0x03, 0x0c, n]);
    der.extend_from_slice(cn.as_bytes());
    der
}

fn bc(cert: &Cert<'_>) -> BasicConstraints {
    BasicConstraints::from_der(cert.basic_constraints().unwrap()).unwrap()
}

fn ku(cert: &Cert<'_>) -> KeyUsage {
    KeyUsage::from_der(cert.key_usage().unwrap()).unwrap()
}

#[test]
fn root() {
    let c = Cert::parse(ROOT).unwrap();
    assert_eq!(c.serial(), [1]);
    assert_eq!(c.issuer(), name("Test Root"));
    assert_eq!(c.subject(), name("Test Root"));
    // notBefore is a UTCTime, notAfter (2051) a GeneralizedTime
    assert_eq!((c.not_before(), c.not_after()), (JAN_2026, JAN_2051));
    assert!(bc(&c).is_ca());
    assert_eq!(bc(&c).path_len_constraint(), Some(1));
    assert!(ku(&c).key_cert_sign() && !ku(&c).digital_signature());
    assert!(ku(&c).is_set(KeyUsage::CRL_SIGN));
    assert_eq!(c.extended_key_usage(), None);
    assert_eq!(c.subject_alt_name(), None);
    assert_eq!(c.name_constraints(), None);
    let ok = verify_signature(c.signature_algorithm(), c.spki(), c.tbs(), c.signature());
    assert_eq!(ok, Ok(()));
}

#[test]
fn intermediate() {
    let c = Cert::parse(INTER).unwrap();
    assert_eq!(c.serial(), [2]);
    assert_eq!(c.issuer(), Cert::parse(ROOT).unwrap().subject());
    assert_eq!(c.subject(), name("Test Intermediate"));
    assert_eq!((c.not_before(), c.not_after()), (JAN_2026, JAN_2036));
    assert!(bc(&c).is_ca());
    assert_eq!(bc(&c).path_len_constraint(), Some(0));
    assert!(ku(&c).key_cert_sign());
    let eku = ExtendedKeyUsage::from_der(c.extended_key_usage().unwrap()).unwrap();
    assert!(eku.server_auth());
    assert_eq!(eku.purposes().count(), 1);
    let root = Cert::parse(ROOT).unwrap();
    let ok = verify_signature(c.signature_algorithm(), root.spki(), c.tbs(), c.signature());
    assert_eq!(ok, Ok(()));
}

#[test]
fn leaf() {
    let c = Cert::parse(LEAF).unwrap();
    assert_eq!(c.der(), LEAF);
    assert_eq!(c.serial(), [3]);
    assert_eq!(c.issuer(), name("Test Intermediate"));
    assert_eq!(c.subject(), name("leaf.example.com"));
    assert_eq!((c.not_before(), c.not_after()), (JAN_2026, JAN_2027));
    assert!(!bc(&c).is_ca());
    assert_eq!(bc(&c).path_len_constraint(), None);
    assert!(ku(&c).digital_signature() && !ku(&c).key_cert_sign());
    let eku = ExtendedKeyUsage::from_der(c.extended_key_usage().unwrap()).unwrap();
    assert!(eku.server_auth());
    let client_auth = [0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x02];
    assert!(eku.contains(&client_auth));
    assert_eq!(
        eku.purposes().collect::<Vec<_>>(),
        [oid::KP_SERVER_AUTH, &client_auth]
    );
    // GeneralNames ::= SEQUENCE { [2] IA5String "leaf.example.com" }
    let mut san = vec![0x30, 18, 0x82, 16];
    san.extend_from_slice(b"leaf.example.com");
    assert_eq!(c.subject_alt_name(), Some(san.as_slice()));
    // SKI, AKI, AIA, CRL distribution points and policies are non-critical
    // and dropped without error
    let inter = Cert::parse(INTER).unwrap();
    let ok = verify_signature(
        c.signature_algorithm(),
        inter.spki(),
        c.tbs(),
        c.signature(),
    );
    assert_eq!(ok, Ok(()));
}

#[test]
fn eku_without_server_auth() {
    let c = Cert::parse(cert!("client")).unwrap();
    let eku = ExtendedKeyUsage::from_der(c.extended_key_usage().unwrap()).unwrap();
    assert!(!eku.server_auth());
    assert_eq!(c.basic_constraints(), None);
}

#[test]
fn empty_eku_parses_but_does_not_decode() {
    let c = Cert::parse(cert!("empty_eku")).unwrap();
    assert_eq!(c.extended_key_usage(), Some([0x30, 0x00].as_slice()));
    assert_eq!(
        ExtendedKeyUsage::from_der(c.extended_key_usage().unwrap()),
        Err(Error::EmptyEkuExtension)
    );
}

#[test]
fn unknown_extensions() {
    assert_eq!(
        Cert::parse(cert!("crit_unknown")),
        Err(Error::UnsupportedCriticalExtension)
    );
    let c = Cert::parse(cert!("noncrit_unknown")).unwrap();
    assert_eq!(c.key_usage(), None);
    assert_eq!(c.extended_key_usage(), None);
}

#[test]
fn refused_certificates() {
    assert_eq!(Cert::parse(cert!("v1")), Err(Error::UnsupportedCertVersion));
    assert_eq!(Cert::parse(cert!("dup")), Err(Error::MalformedExtensions));
    assert_eq!(
        Cert::parse(cert!("alg_mismatch")),
        Err(Error::SignatureAlgorithmMismatch)
    );
}

#[test]
fn trailing_and_truncated_input() {
    let mut extended = LEAF.to_vec();
    extended.push(0);
    assert_eq!(Cert::parse(&extended), Err(Error::TrailingData));
    assert_eq!(Cert::parse(&LEAF[..LEAF.len() - 1]), Err(Error::BadDer));
    assert_eq!(Cert::parse(&[]), Err(Error::BadDer));
}

// grows the length of the outer SEQUENCE and of tbsCertificate (both in
// the two-byte long form) and inserts `extra` at the end of the tbs
fn with_tbs_tail(der: &[u8], extra: &[u8]) -> Vec<u8> {
    assert_eq!((der[1], der[5]), (0x82, 0x82));
    let outer = usize::from(u16::from_be_bytes([der[2], der[3]]));
    let tbs = usize::from(u16::from_be_bytes([der[6], der[7]]));
    let mut out = der[..8 + tbs].to_vec();
    out.extend_from_slice(extra);
    out.extend_from_slice(&der[8 + tbs..]);
    let (o, t) = (outer + extra.len(), tbs + extra.len());
    out[2..4].copy_from_slice(&u16::try_from(o).unwrap().to_be_bytes());
    out[6..8].copy_from_slice(&u16::try_from(t).unwrap().to_be_bytes());
    out
}

#[test]
fn trailing_data_inside_tbs() {
    assert_eq!(
        Cert::parse(&with_tbs_tail(LEAF, &[0x05, 0x00])),
        Err(Error::TrailingData)
    );
}

#[test]
fn mutating_the_outer_algorithm_is_a_mismatch() {
    // the outer AlgorithmIdentifier ends with the last arc of
    // ecdsa-with-SHA256 (0x02); make it ecdsa-with-SHA384
    let c = Cert::parse(LEAF).unwrap();
    let at = 4 + c.tbs().len() + c.signature_algorithm().len() - 1;
    let mut der = LEAF.to_vec();
    assert_eq!(der[at], 0x02);
    der[at] = 0x03;
    assert_eq!(Cert::parse(&der), Err(Error::SignatureAlgorithmMismatch));
}
