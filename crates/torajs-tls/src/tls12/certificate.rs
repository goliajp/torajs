//! The server's TLS 1.2 `Certificate` (RFC 5246 §7.4.2) and
//! `CertificateRequest` (RFC 5246 §7.4.4).

use super::rsa_suite;
use crate::cipher_suite::CipherSuite;
use crate::client::ServerCertVerifier;
use crate::client::certificate::Authority;
use crate::codec::Reader;
use crate::conn::certificate::{CERTIFICATE, KeyKind, MAX_INTERMEDIATES, PeerKey, check_entries};
use crate::conn::message_body;
use crate::error::Error;
use crate::registry::NamedGroup;

/// `certificate_request` (RFC 5246 §7.4).
pub(crate) const CERTIFICATE_REQUEST: u8 = 13;

/// The client's answer to a `CertificateRequest`: a `Certificate` with an
/// empty `certificate_list`, since it has no certificate (RFC 5246
/// §7.4.6).
pub(crate) const EMPTY_CERTIFICATE: [u8; 7] = [CERTIFICATE, 0, 0, 3, 0, 0, 0];

/// What the server's certificate is checked against: the client's RSA
/// floor and groups, and the chosen suite.
pub(crate) struct CertCheck<'a> {
    pub(crate) min_rsa_bits: u16,
    pub(crate) groups: &'a [NamedGroup],
    pub(crate) suite: CipherSuite,
}

/// Reads a TLS 1.2 `Certificate` (header included), checks the chain
/// with the verifier, and returns the end-entity key.
///
/// The list must not be empty and no entry may be (`decode_error`);
/// more certificates than this crate keeps are an
/// `unsupported_certificate`. The key must fit the suite, RSA for
/// ECDHE_RSA and P-256 or P-384 for ECDHE_ECDSA, and an ECDSA key's curve
/// must be one the client offered (RFC 8422 §5.3); otherwise
/// `illegal_parameter`.
pub(crate) fn read<V: ServerCertVerifier>(
    message: &[u8],
    check: &CertCheck<'_>,
    authority: &Authority<'_, V>,
) -> Result<PeerKey, Error> {
    let mut entries = [&[][..]; 1 + MAX_INTERMEDIATES];
    let count = read_entries(message, &mut entries)?;
    let certs = entries.get(..count).ok_or(Error::UnsupportedCertificate)?;
    let key = check_entries(certs, check.min_rsa_bits, |leaf, intermediates| {
        authority.verifier.verify_server_cert(
            leaf,
            intermediates,
            &authority.server_name,
            authority.now,
        )
    })?
    .ok_or(Error::DecodeError)?;
    let fits = match key.kind {
        KeyKind::Rsa => rsa_suite(check.suite),
        KeyKind::P256 => !rsa_suite(check.suite) && check.groups.contains(&NamedGroup::Secp256r1),
        KeyKind::P384 => !rsa_suite(check.suite) && check.groups.contains(&NamedGroup::Secp384r1),
    };
    if !fits {
        return Err(Error::IllegalParameter);
    }
    Ok(key)
}

/// Splits `certificate_list<0..2^24-1>` of `ASN.1Cert<1..2^24-1>` into
/// `entries`, returning how many there are.
fn read_entries<'m>(message: &'m [u8], entries: &mut [&'m [u8]]) -> Result<usize, Error> {
    let body = message_body(message, CERTIFICATE)?;
    let mut r = Reader::new(body);
    let list = r.read_u24_prefixed()?;
    r.finish()?;
    if list.is_empty() {
        return Err(Error::DecodeError);
    }
    let mut r = Reader::new(list);
    let mut count = 0;
    while !r.is_empty() {
        let cert = r.read_u24_prefixed()?;
        if cert.is_empty() {
            return Err(Error::DecodeError);
        }
        let slot = entries
            .get_mut(count)
            .ok_or(Error::UnsupportedCertificate)?;
        *slot = cert;
        count = count.saturating_add(1);
    }
    Ok(count)
}

/// Reads a `CertificateRequest` (header included): `certificate_types`
/// not empty, `supported_signature_algorithms` not empty and of pairs,
/// and every entry of `certificate_authorities` not empty. The client
/// answers with [`EMPTY_CERTIFICATE`], so nothing is kept.
pub(crate) fn read_request(message: &[u8]) -> Result<(), Error> {
    let body = message_body(message, CERTIFICATE_REQUEST)?;
    let mut r = Reader::new(body);
    let types = r.read_u8_prefixed()?;
    let schemes = r.read_u16_prefixed()?;
    let authorities = r.read_u16_prefixed()?;
    r.finish()?;
    if types.is_empty() || schemes.is_empty() || schemes.len() % 2 != 0 {
        return Err(Error::DecodeError);
    }
    let mut r = Reader::new(authorities);
    while !r.is_empty() {
        if r.read_u16_prefixed()?.is_empty() {
            return Err(Error::DecodeError);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
