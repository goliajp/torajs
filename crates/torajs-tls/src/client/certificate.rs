//! The server's `Certificate` (§4.4.2), checked against the name the
//! client expects, and a `CertificateRequest` (§4.3.2).

use torajs_x509::{ServerName, UnixTime};

use super::{ClientConfig, ServerCertVerifier, ext};
use crate::codec::Reader;
use crate::conn::certificate::{self as peer, CERTIFICATE, PeerKey};
use crate::conn::message_body;
use crate::error::Error;

/// `certificate_request` (§4).
pub(crate) const CERTIFICATE_REQUEST: u8 = 13;

/// What the server's chain is checked with.
pub(crate) struct Authority<'n, V> {
    pub(crate) verifier: V,
    pub(crate) server_name: ServerName<'n>,
    pub(crate) now: UnixTime,
}

/// Reads a `Certificate` message (header included), checks the chain with
/// the verifier, and returns the end-entity key (§4.4.2, §4.4.2.4).
///
/// The `certificate_request_context` must be empty; the list must not
/// be (`decode_error`); no entry may carry extensions, since the client
/// asks for none (`unsupported_extension`).
pub(super) fn read<V: ServerCertVerifier>(
    message: &[u8],
    config: &ClientConfig<'_>,
    authority: &Authority<'_, V>,
) -> Result<PeerKey, Error> {
    peer::read(
        message,
        &[],
        config.min_rsa_bits(),
        |leaf, intermediates| {
            authority.verifier.verify_server_cert(
                leaf,
                intermediates,
                &authority.server_name,
                authority.now,
            )
        },
    )?
    .ok_or(Error::DecodeError)
}

/// The client's `Certificate` when the server asked for one during the
/// handshake and the client has no credential: an empty
/// `certificate_request_context`, as the request's must be, and no
/// certificates (§4.4.2).
pub(super) const EMPTY_CERTIFICATE: [u8; 8] = [CERTIFICATE, 0, 0, 4, 0, 0, 0, 0];

/// Reads a `CertificateRequest` received during the handshake (§4.3.2)
/// and returns the list of its `signature_algorithms`, two bytes a
/// scheme. A client without a credential answers with
/// [`EMPTY_CERTIFICATE`] whatever the list holds.
///
/// The `certificate_request_context` must be empty, as §4.3.2 requires
/// during the handshake (`decode_error`, as BoringSSL and rustls send);
/// a non-empty one belongs to post-handshake authentication (§4.6.2),
/// which this release does not handle. `signature_algorithms` must be
/// present and well formed (`missing_extension`, `decode_error`). An
/// extension listed twice is a `decode_error`, as for the server reading
/// a `ClientHello` (§4.2 names no alert); one this crate knows that
/// belongs to other messages is an `illegal_parameter` (§4.2); any other
/// is ignored, as §4.3.2 asks.
pub(super) fn read_request(message: &[u8]) -> Result<&[u8], Error> {
    let body = message_body(message, CERTIFICATE_REQUEST)?;
    let mut r = Reader::new(body);
    if !r.read_u8_prefixed()?.is_empty() {
        return Err(Error::DecodeError);
    }
    let block = r.read_u16_prefixed()?;
    r.finish()?;

    let mut schemes = None;
    // the types seen so far, for refusing repeats without storage: every
    // type this crate acts on here is below 64
    let mut seen = 0u64;
    let mut r = Reader::new(block);
    while !r.is_empty() {
        let extension_type = r.read_u16()?;
        let data = r.read_u16_prefixed()?;
        if extension_type < 64 {
            let bit = 1u64 << extension_type;
            if seen & bit != 0 {
                return Err(Error::DecodeError);
            }
            seen |= bit;
        }
        match extension_type {
            ext::SIGNATURE_ALGORITHMS => schemes = Some(data),
            ext::SERVER_NAME
            | ext::SUPPORTED_GROUPS
            | ext::ALPN
            | ext::RECORD_SIZE_LIMIT
            | ext::SUPPORTED_VERSIONS
            | ext::COOKIE
            | ext::KEY_SHARE => return Err(Error::IllegalParameter),
            _ => {}
        }
    }
    let mut r = Reader::new(schemes.ok_or(Error::MissingExtension)?);
    let list = r.read_u16_prefixed()?;
    r.finish()?;
    if list.is_empty() || list.len() % 2 != 0 {
        return Err(Error::DecodeError);
    }
    Ok(list)
}
