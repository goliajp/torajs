//! `EncryptedExtensions` (§4.3.1): the server's answers to the client's
//! offers that need no key exchange.

use super::{ClientConfig, MAX_RECORD_SIZE_LIMIT, ext};
use crate::codec::Reader;
use crate::error::Error;
use crate::registry::SignatureScheme;

/// `encrypted_extensions` (§4).
pub(crate) const ENCRYPTED_EXTENSIONS: u8 = 8;

/// The smallest `record_size_limit` a peer may send (RFC 8449 §4).
const MIN_RECORD_SIZE_LIMIT: u16 = 64;

/// What the server settled in its `EncryptedExtensions`, and the scheme
/// of its `CertificateVerify`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct Negotiated<'c> {
    /// The ALPN protocol, as listed in the configuration.
    pub(super) alpn: Option<&'c [u8]>,
    /// The server's `record_size_limit`, capped at 2^14 + 1.
    pub(super) record_size_limit: Option<u16>,
    /// The scheme the server signed its `CertificateVerify` with.
    pub(super) signature_scheme: Option<SignatureScheme>,
}

/// Reads an `EncryptedExtensions` message (header included) and checks
/// each extension against what `config` offered (§4.2, §4.3.1).
///
/// - `server_name` only when the client sent one, with empty data (RFC
///   6066 §3); `supported_groups` as a well-formed list, whose content
///   the client does not act on (§4.2.7); ALPN only when offered, naming
///   exactly one of the offered protocols (RFC 7301 §3.1);
///   `record_size_limit` of at least 64 (RFC 8449 §4).
/// - An extension this crate knows that is defined for other messages
///   (`supported_versions`, `key_share`, `signature_algorithms`,
///   `cookie`) is an `illegal_parameter` (§4.2), as is any extension
///   listed twice; any other extension the client did not offer is an
///   `unsupported_extension`.
pub(super) fn read<'c>(message: &[u8], config: &ClientConfig<'c>) -> Result<Negotiated<'c>, Error> {
    let mut r = Reader::new(message);
    if r.read_u8()? != ENCRYPTED_EXTENSIONS {
        return Err(Error::UnexpectedMessage);
    }
    let body = r.read_u24_prefixed()?;
    r.finish()?;
    let mut r = Reader::new(body);
    let block = r.read_u16_prefixed()?;
    r.finish()?;

    let mut negotiated = Negotiated::default();
    // the types seen so far, for refusing repeats without storage: every
    // type this crate accepts here is below 64
    let mut seen = 0u64;
    let mut r = Reader::new(block);
    while !r.is_empty() {
        let extension_type = r.read_u16()?;
        let data = r.read_u16_prefixed()?;
        if extension_type < 64 {
            let bit = 1u64 << extension_type;
            if seen & bit != 0 {
                return Err(Error::IllegalParameter);
            }
            seen |= bit;
        }
        match extension_type {
            ext::SERVER_NAME if config.server_name().is_some() => {
                if !data.is_empty() {
                    return Err(Error::DecodeError);
                }
            }
            ext::SUPPORTED_GROUPS => read_group_list(data)?,
            ext::ALPN if !config.alpn().is_empty() => {
                negotiated.alpn = Some(read_alpn(data, config.alpn())?);
            }
            ext::RECORD_SIZE_LIMIT => {
                negotiated.record_size_limit = Some(read_record_size_limit(data)?);
            }
            ext::SUPPORTED_VERSIONS | ext::KEY_SHARE | ext::SIGNATURE_ALGORITHMS | ext::COOKIE => {
                return Err(Error::IllegalParameter);
            }
            _ => return Err(Error::UnsupportedExtension),
        }
    }
    Ok(negotiated)
}

/// `NamedGroupList` (§4.2.7): `NamedGroup named_group_list<2..2^16-1>`.
/// Groups this crate does not know are allowed; the list is the server's
/// preference, for later connections.
fn read_group_list(data: &[u8]) -> Result<(), Error> {
    let mut r = Reader::new(data);
    let list = r.read_u16_prefixed()?;
    r.finish()?;
    if list.is_empty() || list.len() % 2 != 0 {
        return Err(Error::DecodeError);
    }
    Ok(())
}

/// `ProtocolNameList` (RFC 7301 §3.1) of a server: exactly one
/// `ProtocolName<1..2^8-1>`, which must be one of `offered`. The name
/// returned is the configuration's own.
fn read_alpn<'c>(data: &[u8], offered: &[&'c [u8]]) -> Result<&'c [u8], Error> {
    let mut r = Reader::new(data);
    let list = r.read_u16_prefixed()?;
    r.finish()?;
    let mut r = Reader::new(list);
    let name = r.read_u8_prefixed()?;
    if name.is_empty() {
        return Err(Error::DecodeError);
    }
    if !r.is_empty() {
        return Err(Error::IllegalParameter);
    }
    offered
        .iter()
        .find(|p| **p == name)
        .copied()
        .ok_or(Error::IllegalParameter)
}

/// `uint16 RecordSizeLimit` (RFC 8449 §4). A value above the TLS 1.3
/// maximum is taken as that maximum: RFC 8449 lets a client abort on it
/// but does not require it.
fn read_record_size_limit(data: &[u8]) -> Result<u16, Error> {
    let mut r = Reader::new(data);
    let limit = r.read_u16()?;
    r.finish()?;
    if limit < MIN_RECORD_SIZE_LIMIT {
        return Err(Error::IllegalParameter);
    }
    Ok(limit.min(MAX_RECORD_SIZE_LIMIT))
}

#[cfg(test)]
mod tests {
    use super::{ENCRYPTED_EXTENSIONS, read};
    use crate::client::ClientConfig;

    const ALPN: &[&[u8]] = &[b"h2", b"http/1.1"];

    #[test]
    fn what_the_server_settled_is_kept() {
        let config = ClientConfig::new().with_alpn(ALPN).unwrap();
        let message = [
            ENCRYPTED_EXTENSIONS,
            0,
            0,
            17,
            0,
            15, // header, block length
            0,
            16,
            0,
            5,
            0,
            3,
            2,
            b'h',
            b'2', // ALPN "h2"
            0,
            28,
            0,
            2,
            0xff,
            0xff, // record_size_limit 65535
        ];
        let negotiated = read(&message, &config).unwrap();
        // the configuration's own name, not the message's
        assert!(core::ptr::eq(negotiated.alpn.unwrap(), ALPN[0]));
        assert_eq!(negotiated.record_size_limit, Some(0x4001));
        let empty = [ENCRYPTED_EXTENSIONS, 0, 0, 2, 0, 0];
        let negotiated = read(&empty, &config).unwrap();
        assert_eq!(
            (negotiated.alpn, negotiated.record_size_limit),
            (None, None)
        );
    }
}
