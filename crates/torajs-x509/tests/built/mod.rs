//! Certificates assembled from the fields of `data/certs/leaf.der`, for
//! shapes OpenSSL will not write. Parsing does not check the signature,
//! so the leaf's own signature is reused.

use torajs_x509::Cert;

const LEAF: &[u8] = include_bytes!("../data/certs/leaf.der");

pub const V3: &[u8] = &[0xa0, 0x03, 0x02, 0x01, 0x02];

pub fn leaf() -> Cert<'static> {
    Cert::parse(LEAF).unwrap()
}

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

// Extension ::= SEQUENCE { extnID, critical BOOLEAN DEFAULT FALSE, extnValue }
pub fn ext(id: &[u8], critical: &[u8], value: &[u8]) -> Vec<u8> {
    let mut body = tlv(0x06, id);
    body.extend_from_slice(critical);
    body.extend_from_slice(&tlv(0x04, value));
    tlv(0x30, &body)
}

// the leaf's fields around `version`, `between` (after the key, where the
// unique identifiers go) and `exts` (the contents of the [3] wrapper, or
// no wrapper at all for None); valid from 2026-01-01 to `not_after`, a
// UTCTime
pub fn build(version: &[u8], between: &[u8], exts: Option<&[u8]>, not_after: &[u8]) -> Vec<u8> {
    let leaf = leaf();
    let mut tbs = version.to_vec();
    tbs.extend_from_slice(&tlv(0x02, leaf.serial()));
    tbs.extend_from_slice(leaf.signature_algorithm());
    tbs.extend_from_slice(leaf.issuer());
    let mut validity = tlv(0x17, b"260101000000Z");
    validity.extend_from_slice(&tlv(0x17, not_after));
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
