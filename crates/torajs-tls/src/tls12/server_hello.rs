//! A TLS 1.2 `ServerHello` (RFC 5246 §7.4.1.3), checked against what the
//! client offered.

use crate::cipher_suite::CipherSuite;
use crate::client::server_hello::{DOWNGRADE_SENTINELS, Fields};
use crate::client::{RANDOM_LEN, TLS12, ext};
use crate::codec::Reader;
use crate::error::Error;

use super::ext as ext12;

/// The least `record_size_limit` a peer may send (RFC 8449 §4).
const MIN_RECORD_SIZE_LIMIT: u16 = 64;

/// What the client offered that a TLS 1.2 `ServerHello` is checked
/// against.
pub(crate) struct Offer12<'o, 'c> {
    pub(crate) suites: &'o [CipherSuite],
    pub(crate) alpn: &'c [&'c [u8]],
    pub(crate) sent_server_name: bool,
    /// The `legacy_session_id` of the `ClientHello`.
    pub(crate) session_id: &'o [u8],
}

/// What a TLS 1.2 `ServerHello` settled. The session id is not kept:
/// the client resumes no session.
#[derive(Debug)]
pub(crate) struct ServerHello12<'m, 'c> {
    pub(crate) random: &'m [u8; RANDOM_LEN],
    pub(crate) suite: CipherSuite,
    /// The protocol the server chose, as the client's own entry.
    pub(crate) alpn: Option<&'c [u8]>,
    pub(crate) record_size_limit: Option<u16>,
}

/// Reads a TLS 1.2 `ServerHello` (header included), in the order of the
/// checks: the downgrade sentinel (RFC 8446 §4.1.3) before the version,
/// then `legacy_version` 0x0303, the session id, the suite, the
/// compression method and the extensions; a server without
/// `extended_master_secret` is refused last.
pub(crate) fn read<'m, 'c>(
    message: &'m [u8],
    offer: &Offer12<'_, 'c>,
) -> Result<ServerHello12<'m, 'c>, Error> {
    let fields = Fields::read(message)?;
    let tail = &fields.random[RANDOM_LEN - 8..];
    if DOWNGRADE_SENTINELS.iter().any(|s| s[..] == *tail) {
        return Err(Error::Downgrade);
    }
    if legacy_version(message)? != TLS12 {
        return Err(Error::ProtocolVersion);
    }
    // an echo of the client's random session id claims a session the
    // client never had
    if !fields.session_id_echo.is_empty() && fields.session_id_echo == offer.session_id {
        return Err(Error::IllegalParameter);
    }
    let suite = CipherSuite::from_code(fields.suite_code)
        .filter(|s| offer.suites.contains(s))
        .ok_or(Error::IllegalParameter)?;
    if fields.compression != 0 {
        return Err(Error::IllegalParameter);
    }
    let exts = read_extensions(fields.extensions, offer)?;
    if !exts.extended_master_secret {
        return Err(Error::ExtendedMasterSecretRequired);
    }
    Ok(ServerHello12 {
        random: fields.random,
        suite,
        alpn: exts.alpn,
        record_size_limit: exts.record_size_limit,
    })
}

/// The `legacy_version` of a server's hello, which names the version in
/// TLS 1.2 (RFC 5246 §7.4.1.3).
fn legacy_version(message: &[u8]) -> Result<u16, Error> {
    let mut r = Reader::new(message);
    r.read_bytes(4)?;
    r.read_u16()
}

/// What the extensions of a TLS 1.2 `ServerHello` said.
#[derive(Default)]
struct Extensions<'c> {
    extended_master_secret: bool,
    alpn: Option<&'c [u8]>,
    record_size_limit: Option<u16>,
}

fn read_extensions<'c>(block: &[u8], offer: &Offer12<'_, 'c>) -> Result<Extensions<'c>, Error> {
    let mut exts = Extensions::default();
    // the types seen, for refusing repeats without storage: every type
    // read here maps to one of the bits
    let mut seen = 0u16;
    let mut r = Reader::new(block);
    while !r.is_empty() {
        let extension_type = r.read_u16()?;
        let data = r.read_u16_prefixed()?;
        let bit = match extension_type {
            ext12::EXTENDED_MASTER_SECRET => 0,
            ext12::RENEGOTIATION_INFO => 1,
            ext12::EC_POINT_FORMATS => 2,
            ext::SERVER_NAME => 3,
            ext::ALPN => 4,
            ext::RECORD_SIZE_LIMIT => 5,
            // defined for TLS 1.3 only, or for other messages (RFC 8446 §4.2)
            ext::KEY_SHARE
            | ext::COOKIE
            | ext::PRE_SHARED_KEY
            | ext::SUPPORTED_GROUPS
            | ext::SIGNATURE_ALGORITHMS
            | ext::SUPPORTED_VERSIONS => return Err(Error::IllegalParameter),
            // never offered: session_ticket, status_request and the rest
            _ => return Err(Error::UnsupportedExtension),
        };
        if seen & (1 << bit) != 0 {
            return Err(Error::IllegalParameter);
        }
        seen |= 1 << bit;
        match extension_type {
            ext12::EXTENDED_MASTER_SECRET => {
                Reader::new(data).finish()?;
                exts.extended_master_secret = true;
            }
            ext12::RENEGOTIATION_INFO => renegotiation_info(data)?,
            ext12::EC_POINT_FORMATS => ec_point_formats(data)?,
            ext::SERVER_NAME => server_name(data, offer)?,
            ext::ALPN => exts.alpn = Some(alpn(data, offer.alpn)?),
            _ => exts.record_size_limit = Some(record_size_limit(data)?),
        }
    }
    Ok(exts)
}

/// The empty `renegotiated_connection` of an initial handshake: one zero
/// byte (RFC 5746 §3.4). Its absence is accepted, since the client never
/// renegotiates (RFC 5746 §4.1 leaves that to the client).
fn renegotiation_info(data: &[u8]) -> Result<(), Error> {
    if data == [0] {
        Ok(())
    } else {
        Err(Error::BadRenegotiationInfo)
    }
}

/// A non-empty list that holds `uncompressed` (0), the only format the
/// client takes (RFC 8422 §5.1.2).
fn ec_point_formats(data: &[u8]) -> Result<(), Error> {
    let mut r = Reader::new(data);
    let formats = r.read_u8_prefixed()?;
    r.finish()?;
    if formats.is_empty() {
        return Err(Error::DecodeError);
    }
    if !formats.contains(&0) {
        return Err(Error::IllegalParameter);
    }
    Ok(())
}

/// Empty, and only when the client sent a name (RFC 6066 §3).
fn server_name(data: &[u8], offer: &Offer12<'_, '_>) -> Result<(), Error> {
    if !offer.sent_server_name {
        return Err(Error::UnsupportedExtension);
    }
    Reader::new(data).finish()
}

/// Exactly one protocol, one the client offered (RFC 7301 §3.1); the
/// client's own entry for it.
fn alpn<'c>(data: &[u8], offered: &'c [&'c [u8]]) -> Result<&'c [u8], Error> {
    if offered.is_empty() {
        return Err(Error::UnsupportedExtension);
    }
    let mut r = Reader::new(data);
    let list = r.read_u16_prefixed()?;
    r.finish()?;
    let mut r = Reader::new(list);
    let name = r.read_u8_prefixed()?;
    if !r.is_empty() {
        return Err(Error::IllegalParameter);
    }
    offered
        .iter()
        .copied()
        .find(|p| *p == name)
        .ok_or(Error::IllegalParameter)
}

/// Two bytes, at least 64 (RFC 8449 §4).
fn record_size_limit(data: &[u8]) -> Result<u16, Error> {
    let mut r = Reader::new(data);
    let limit = r.read_u16()?;
    r.finish()?;
    if limit < MIN_RECORD_SIZE_LIMIT {
        return Err(Error::IllegalParameter);
    }
    Ok(limit)
}

#[cfg(test)]
mod tests;
