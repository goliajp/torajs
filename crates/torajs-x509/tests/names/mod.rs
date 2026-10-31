//! Certificates assembled around a chosen subject and subject alternative
//! name, and name constraints, for the name tests. Parsing does not check
//! the signature, so the fields and signature of `data/certs/leaf.der` are
//! reused.

#![allow(dead_code)] // each test file uses part of the helpers

use torajs_x509::{Budget, Cert, Error, NameConstraints};

const LEAF: &[u8] = include_bytes!("../data/certs/leaf.der");
const ID_CE_SAN: &[u8] = &[0x55, 0x1d, 0x11];

pub const EMPTY_SUBJECT: &[u8] = &[0x30, 0x00];

pub fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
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

pub fn dns(name: &str) -> Vec<u8> {
    tlv(0x82, name.as_bytes())
}

pub fn ip(addr: &[u8]) -> Vec<u8> {
    tlv(0x87, addr)
}

// directoryName [4] EXPLICIT Name: one RDN, CN=x
pub fn directory() -> Vec<u8> {
    let atv = [&tlv(0x06, &[0x55, 0x04, 0x03])[..], &tlv(0x0c, b"x")].concat();
    tlv(0xa4, &tlv(0x30, &tlv(0x31, &tlv(0x30, &atv))))
}

// GeneralNames, the value of the subject alternative name extension
pub fn san(names: &[Vec<u8>]) -> Vec<u8> {
    tlv(0x30, &names.concat())
}

// the leaf with `subject` (the leaf's own when None) and the given
// subject alternative name extension value, if any
pub fn cert(subject: Option<&[u8]>, san: Option<&[u8]>) -> Vec<u8> {
    let leaf = Cert::parse(LEAF).unwrap();
    let mut tbs = vec![0xa0, 0x03, 0x02, 0x01, 0x02];
    tbs.extend_from_slice(&tlv(0x02, leaf.serial()));
    tbs.extend_from_slice(leaf.signature_algorithm());
    tbs.extend_from_slice(leaf.issuer());
    let mut validity = tlv(0x17, b"260101000000Z");
    validity.extend_from_slice(&tlv(0x17, b"270101000000Z"));
    tbs.extend_from_slice(&tlv(0x30, &validity));
    tbs.extend_from_slice(subject.unwrap_or(leaf.subject()));
    tbs.extend_from_slice(leaf.spki());
    if let Some(san) = san {
        let mut ext = tlv(0x06, ID_CE_SAN);
        ext.extend_from_slice(&tlv(0x04, san));
        tbs.extend_from_slice(&tlv(0xa3, &tlv(0x30, &tlv(0x30, &ext))));
    }
    let mut cert = tlv(0x30, &tbs);
    cert.extend_from_slice(leaf.signature_algorithm());
    let mut sig = vec![0];
    sig.extend_from_slice(leaf.signature());
    cert.extend_from_slice(&tlv(0x03, &sig));
    tlv(0x30, &cert)
}

pub const BUDGET: Budget = Budget::new(0, 0, 1000);

pub fn subtrees(tag: u8, bases: &[Vec<u8>]) -> Vec<u8> {
    let trees: Vec<u8> = bases.iter().flat_map(|b| tlv(0x30, b)).collect();
    tlv(tag, &trees)
}

// NameConstraints with the given permitted and excluded bases; an empty
// slice leaves the list out
pub fn nc(permitted: &[Vec<u8>], excluded: &[Vec<u8>]) -> Vec<u8> {
    let mut body = Vec::new();
    if !permitted.is_empty() {
        body.extend(subtrees(0xa0, permitted));
    }
    if !excluded.is_empty() {
        body.extend(subtrees(0xa1, excluded));
    }
    tlv(0x30, &body)
}

pub fn check_with(
    constraints: &[u8],
    subject: &[u8],
    entries: Option<&[Vec<u8>]>,
) -> Result<(), Error> {
    let nc = NameConstraints::from_der(constraints)?;
    let der = cert(Some(subject), entries.map(san).as_deref());
    let mut budget = BUDGET;
    nc.check(&Cert::parse(&der).unwrap(), &mut budget)
}

// one presented name, empty subject
pub fn check(constraints: &[u8], entry: Vec<u8>) -> Result<(), Error> {
    check_with(constraints, EMPTY_SUBJECT, Some(&[entry]))
}

pub type Outcome = Result<(), Error>;

pub const OK: Result<(), Error> = Ok(());
pub const VIOLATION: Result<(), Error> = Err(Error::NameConstraintViolation);
