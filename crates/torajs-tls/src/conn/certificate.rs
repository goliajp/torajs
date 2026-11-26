//! The peer's `Certificate` (§4.4.2) and the key of its end-entity
//! certificate, read the same way by either side.

use torajs_x509::der::Reader as DerReader;
use torajs_x509::ext::KeyUsage;
use torajs_x509::{Cert, oid};

use super::message_body;
use crate::codec::Reader;
use crate::error::Error;
use crate::rejection::Rejection;

/// `certificate` (§4).
pub(crate) const CERTIFICATE: u8 = 11;

/// The most certificates after the end-entity one that a `Certificate`
/// message may carry: twice the longest path `torajs-x509` builds, so
/// that unrelated certificates a server sends along still leave room.
pub const MAX_INTERMEDIATES: usize = 2 * torajs_x509::MAX_PATH_INTERMEDIATES;

/// The largest RSA modulus `torajs-crypto` verifies with, in bits.
const MAX_RSA_BITS: usize = 4096;

/// The default and least floor of the RSA key in the peer's end-entity
/// certificate, on either side: the smallest modulus `torajs-crypto`
/// verifies with, and no stricter than the peers this crate must
/// interoperate with.
pub(crate) const DEFAULT_MIN_RSA_BITS: u16 = 1024;

/// The longest `SubjectPublicKeyInfo` kept for `CertificateVerify`: an
/// RSA key of [`MAX_RSA_BITS`] takes 550 bytes with a 3-byte exponent and
/// 555 with an 8-byte one.
const MAX_SPKI_LEN: usize = 560;

/// The kinds of key a peer may sign `CertificateVerify` with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyKind {
    P256,
    P384,
    Rsa,
}

/// The end-entity certificate's public key, copied out of the message so
/// that `CertificateVerify` may arrive in a later record.
pub(crate) struct PeerKey {
    pub(crate) kind: KeyKind,
    spki: [u8; MAX_SPKI_LEN],
    len: usize,
}

impl PeerKey {
    /// The whole DER `SubjectPublicKeyInfo`.
    pub(crate) fn spki(&self) -> &[u8] {
        &self.spki[..self.len]
    }
}

/// Reads a `Certificate` message (header included), checks the chain with
/// `verify_chain`, and returns the end-entity key; `None` when the list
/// is empty, which only the reader can judge (§4.4.2.4).
///
/// The `certificate_request_context` must equal `request_context`
/// (`illegal_parameter`); no entry may carry extensions, since neither
/// side asks for any (`unsupported_extension`). The key is checked
/// against `min_rsa_bits` before the chain, so that a key TLS cannot use
/// is refused without path building.
pub(crate) fn read<'m>(
    message: &'m [u8],
    request_context: &[u8],
    min_rsa_bits: u16,
    verify_chain: impl FnOnce(&Cert<'m>, &[&'m [u8]]) -> Result<(), Rejection>,
) -> Result<Option<PeerKey>, Error> {
    let mut entries = [&[][..]; 1 + MAX_INTERMEDIATES];
    let count = read_entries(message, request_context, &mut entries)?;
    check_entries(&entries[..count], min_rsa_bits, verify_chain)
}

/// Checks the certificates of a `Certificate` message, end entity first:
/// the end-entity key against `min_rsa_bits`, then the chain with
/// `verify_chain`; returns the end-entity key, `None` when there are no
/// certificates.
pub(crate) fn check_entries<'m>(
    entries: &[&'m [u8]],
    min_rsa_bits: u16,
    verify_chain: impl FnOnce(&Cert<'m>, &[&'m [u8]]) -> Result<(), Rejection>,
) -> Result<Option<PeerKey>, Error> {
    let Some((end_entity, intermediates)) = entries.split_first() else {
        return Ok(None);
    };
    let leaf = Cert::parse(end_entity).map_err(Error::Certificate)?;
    let key = end_entity_key(&leaf, min_rsa_bits)?;
    verify_chain(&leaf, intermediates).map_err(Error::from)?;
    Ok(Some(key))
}

/// Splits the message into its certificates, returning how many there
/// are.
fn read_entries<'m>(
    message: &'m [u8],
    request_context: &[u8],
    entries: &mut [&'m [u8]],
) -> Result<usize, Error> {
    let body = message_body(message, CERTIFICATE)?;
    let mut r = Reader::new(body);
    if r.read_u8_prefixed()? != request_context {
        return Err(Error::IllegalParameter);
    }
    let list = r.read_u24_prefixed()?;
    r.finish()?;
    let mut r = Reader::new(list);
    let mut count = 0;
    while !r.is_empty() {
        let cert_data = r.read_u24_prefixed()?;
        let extensions = r.read_u16_prefixed()?;
        if cert_data.is_empty() {
            return Err(Error::DecodeError);
        }
        if !extensions.is_empty() {
            return Err(Error::UnsupportedExtension);
        }
        let slot = entries
            .get_mut(count)
            .ok_or(Error::UnsupportedCertificate)?;
        *slot = cert_data;
        count += 1;
    }
    Ok(count)
}

/// The end-entity key, if TLS can use it to sign: an ECDSA key on P-256
/// or P-384, or an RSA key (`rsaEncryption`) of at least `min_rsa_bits`
/// and at most [`MAX_RSA_BITS`] bits;
/// and, when the certificate has a key usage extension, one that allows
/// `digitalSignature` (RFC 5280 §4.2.1.3).
pub(crate) fn end_entity_key(leaf: &Cert<'_>, min_rsa_bits: u16) -> Result<PeerKey, Error> {
    if let Some(usage) = leaf.key_usage() {
        let usage = KeyUsage::from_der(usage).map_err(Error::Certificate)?;
        if !usage.digital_signature() {
            return Err(Error::UnsupportedCertificate);
        }
    }
    let spki = leaf.spki();
    let kind = key_kind(spki, min_rsa_bits)
        .map_err(Error::Certificate)?
        .ok_or(Error::UnsupportedCertificate)?;
    let mut key = PeerKey {
        kind,
        spki: [0; MAX_SPKI_LEN],
        len: spki.len(),
    };
    key.spki
        .get_mut(..spki.len())
        .ok_or(Error::UnsupportedCertificate)?
        .copy_from_slice(spki);
    Ok(key)
}

/// The kind of the key in `spki`, `None` when TLS cannot use it.
fn key_kind(spki: &[u8], min_rsa_bits: u16) -> Result<Option<KeyKind>, torajs_x509::Error> {
    DerReader::read_all(spki, |r| {
        r.read_sequence(|r| {
            let (algorithm, curve) = r.read_sequence(|r| {
                let algorithm = r.read_oid()?;
                let curve = if r.is_empty() {
                    None
                } else {
                    Some(r.read_tlv()?.2)
                };
                Ok((algorithm, curve))
            })?;
            let key = r.read_bit_string_bytes()?;
            Ok(match (algorithm, curve) {
                (oid::EC_PUBLIC_KEY, Some(curve)) => {
                    match DerReader::read_all(curve, |r| r.read_oid()) {
                        Ok(oid::SECP256R1) => Some(KeyKind::P256),
                        Ok(oid::SECP384R1) => Some(KeyKind::P384),
                        _ => None,
                    }
                }
                (oid::RSA_ENCRYPTION, _) => {
                    let bits = rsa_bits(key)?;
                    (usize::from(min_rsa_bits) <= bits && bits <= MAX_RSA_BITS)
                        .then_some(KeyKind::Rsa)
                }
                _ => None,
            })
        })
    })
}

/// The bit length of the modulus of `RSAPublicKey` (RFC 8017 §A.1.1).
fn rsa_bits(der: &[u8]) -> Result<usize, torajs_x509::Error> {
    let n = DerReader::read_all(der, |r| {
        r.read_sequence(|r| {
            let n = r.read_nonnegative_integer()?;
            r.read_nonnegative_integer()?;
            Ok(n)
        })
    })?;
    // the magnitude has no leading zero byte, unless it is zero itself
    Ok(n.first()
        .map_or(0, |&b| 8 * n.len() - b.leading_zeros() as usize))
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::{KeyKind, key_kind};

    /// A DER TLV with `tag` and `content`.
    fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
        let mut out = std::vec![tag];
        match content.len() {
            n @ 0..0x80 => out.push(n as u8),
            n @ 0x80..0x100 => out.extend_from_slice(&[0x81, n as u8]),
            n => out.extend_from_slice(&[0x82, (n >> 8) as u8, n as u8]),
        }
        out.extend_from_slice(content);
        out
    }

    /// The `SubjectPublicKeyInfo` of an RSA key whose modulus has `bits`
    /// bits, with exponent 65537.
    fn rsa_spki(bits: usize) -> Vec<u8> {
        let mut n = std::vec![0u8; bits.div_ceil(8)];
        n[0] = 1 << ((bits - 1) % 8);
        if n[0] & 0x80 != 0 {
            n.insert(0, 0);
        }
        let mut key = tlv(0x02, &n);
        key.extend_from_slice(&tlv(0x02, &[1, 0, 1]));
        let mut bit_string = std::vec![0];
        bit_string.extend_from_slice(&tlv(0x30, &key));
        // rsaEncryption, NULL parameters
        let algorithm = [6, 9, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 1, 1, 5, 0];
        let mut spki = tlv(0x30, &algorithm);
        spki.extend_from_slice(&tlv(0x03, &bit_string));
        tlv(0x30, &spki)
    }

    #[test]
    fn rsa_keys_are_kept_between_the_floor_and_4096_bits() {
        let cases = [
            (1023, 1024, None),
            (1024, 1024, Some(KeyKind::Rsa)),
            (2047, 2048, None),
            (4096, 1024, Some(KeyKind::Rsa)),
            (4097, 1024, None),
            (4136, 1024, None),
        ];
        for (bits, floor, kind) in cases {
            assert_eq!(key_kind(&rsa_spki(bits), floor), Ok(kind), "{bits}");
        }
    }
}
