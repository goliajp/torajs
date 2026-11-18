//! The client's `ClientHello` (§4.1.2) as a server reads it.

mod codes;
mod extensions;

use extensions::Extensions;

use crate::client::{RANDOM_LEN, TLS13};
use crate::codec::Reader;
use crate::error::Error;
use crate::registry::NamedGroup;

/// `client_hello` (§4).
pub(super) const CLIENT_HELLO: u8 = 1;
/// SSL 3.0's version number.
const SSL3: u16 = 0x0300;
/// `TLS_FALLBACK_SCSV` (RFC 7507 §2).
const TLS_FALLBACK_SCSV: u16 = 0x5600;

/// A `ClientHello`, checked for form and for the rules of §4.1.2, §4.2
/// and §9.2 that a server enforces, with its fields borrowed from the
/// message.
pub(super) struct ClientHello<'m> {
    pub(super) session_id: &'m [u8],
    cipher_suites: &'m [u8],
    exts: Extensions<'m>,
    /// `supported_groups`, `key_share` and `signature_algorithms` are all
    /// present, which a server without pre-shared keys needs (§9.2).
    groups: &'m [u8],
    key_shares: &'m [u8],
    signature_algorithms: &'m [u8],
}

impl<'m> ClientHello<'m> {
    /// Reads a `ClientHello` (header included).
    ///
    /// Malformed data is a `decode_error`; a `legacy_version` of SSL 3.0
    /// or below (§D.5), or a client that does not offer TLS 1.3 in
    /// `supported_versions` (§4.2.1), a `protocol_version`, or an
    /// `inappropriate_fallback` when it also signals `TLS_FALLBACK_SCSV`
    /// (RFC 7507 §3); a compression method other than null alone an `illegal_parameter`
    /// (§4.1.2); the extension rules are those of [`Extensions::read`];
    /// then a missing `supported_groups`, `key_share` or
    /// `signature_algorithms` is a `missing_extension` (§9.2).
    pub(super) fn parse(message: &'m [u8]) -> Result<Self, Error> {
        let mut r = Reader::new(message);
        if r.read_u8()? != CLIENT_HELLO {
            return Err(Error::UnexpectedMessage);
        }
        let body = r.read_u24_prefixed()?;
        r.finish()?;

        let mut r = Reader::new(body);
        // supported_versions decides (§4.2.1), but a legacy_version of
        // 0x0300 aborts the handshake with protocol_version (§D.5), and so
        // does anything older
        if r.read_u16()? <= SSL3 {
            return Err(Error::ProtocolVersion);
        }
        r.read_array::<RANDOM_LEN>()?;
        let session_id = r.read_u8_prefixed()?;
        let cipher_suites = r.read_u16_prefixed()?;
        let compression = r.read_u8_prefixed()?;
        // a ClientHello of TLS 1.2 or earlier may end here; it then lacks
        // supported_versions
        let block = if r.is_empty() {
            &[][..]
        } else {
            r.read_u16_prefixed()?
        };
        r.finish()?;
        if session_id.len() > RANDOM_LEN
            || cipher_suites.len() < 2
            || cipher_suites.len() % 2 != 0
            || compression.is_empty()
        {
            return Err(Error::DecodeError);
        }

        let exts = Extensions::read(block)?;
        if !exts.versions.is_some_and(|list| list_has(list, TLS13)) {
            // a client that does not offer TLS 1.3, the highest version
            // this server supports, offers a lower one: with the fallback
            // SCSV it retried below its best on purpose, which RFC 7507 §3
            // answers with inappropriate_fallback
            return Err(if list_has(cipher_suites, TLS_FALLBACK_SCSV) {
                Error::InappropriateFallback
            } else {
                Error::ProtocolVersion
            });
        }
        if compression != [0] {
            return Err(Error::IllegalParameter);
        }
        exts.check()?;
        let (Some(groups), Some(key_shares), Some(signature_algorithms)) =
            (exts.groups, exts.key_shares, exts.signature_algorithms)
        else {
            return Err(Error::MissingExtension);
        };
        Ok(ClientHello {
            session_id,
            cipher_suites,
            exts,
            groups,
            key_shares,
            signature_algorithms,
        })
    }

    /// Whether the client offers the cipher suite of `code`.
    pub(super) fn offers_suite(&self, code: u16) -> bool {
        list_has(self.cipher_suites, code)
    }

    /// Whether the client supports the group of `code`.
    pub(super) fn supports_group(&self, code: u16) -> bool {
        list_has(self.groups, code)
    }

    /// Whether the client accepts the signature scheme of `code` in a
    /// `CertificateVerify`.
    pub(super) fn accepts_scheme(&self, code: u16) -> bool {
        list_has(self.signature_algorithms, code)
    }

    /// Copies the first code points of `signature_algorithms`, in the
    /// client's order, into `out`, and returns how many: a longer list is
    /// cut short, which leaves the choice of a scheme, made from the whole
    /// list by [`accepts_scheme`](Self::accepts_scheme), unaffected.
    pub(super) fn copy_signature_algorithms(&self, out: &mut [u16]) -> usize {
        let pairs = self.signature_algorithms.as_chunks::<2>().0;
        let n = pairs.len().min(out.len());
        for (slot, &pair) in out.iter_mut().zip(&pairs[..n]) {
            *slot = u16::from_be_bytes(pair);
        }
        n
    }

    /// The client's key share for `group`, if it sent one.
    pub(super) fn key_share(&self, group: NamedGroup) -> Option<&'m [u8]> {
        let mut r = Reader::new(self.key_shares);
        // the entries were checked when the message was read
        while let (Ok(code), Ok(key)) = (r.read_u16(), r.read_u16_prefixed()) {
            if code == group.code() {
                return Some(key);
            }
        }
        None
    }

    /// The number of key shares the client sent.
    pub(super) fn key_share_count(&self) -> usize {
        let mut r = Reader::new(self.key_shares);
        let mut count = 0;
        while r.read_u16().is_ok() && r.read_u16_prefixed().is_ok() {
            count += 1;
        }
        count
    }

    /// The protocols of `application_layer_protocol_negotiation`, when the
    /// client sent it.
    pub(super) fn alpn(&self) -> Option<impl Iterator<Item = &'m [u8]>> {
        let list = self.exts.alpn?;
        let mut r = Reader::new(list);
        Some(core::iter::from_fn(move || r.read_u8_prefixed().ok()))
    }

    /// The host name of `server_name`, when the client sent one that is a
    /// DNS name.
    pub(super) const fn server_name(&self) -> Option<&'m str> {
        self.exts.server_name
    }

    /// The client's `record_size_limit` (RFC 8449), when it sent one.
    pub(super) const fn record_size_limit(&self) -> Option<u16> {
        self.exts.record_size_limit
    }

    /// Whether the client sent `early_data` (§4.2.10).
    pub(super) const fn early_data(&self) -> bool {
        self.exts.early_data
    }
}

/// Whether a list of two-byte code points holds `code`.
fn list_has(list: &[u8], code: u16) -> bool {
    list.as_chunks::<2>()
        .0
        .iter()
        .any(|&pair| u16::from_be_bytes(pair) == code)
}
