//! The server's messages after the handshake (§4.6): `NewSessionTicket`,
//! `KeyUpdate` and `CertificateRequest`.

use super::certificate::CERTIFICATE_REQUEST;
use super::ext;
use crate::codec::Reader;
use crate::error::Error;

/// `new_session_ticket` (§4).
pub(super) const NEW_SESSION_TICKET: u8 = 4;
/// `key_update` (§4).
pub(crate) const KEY_UPDATE: u8 = 24;
/// `early_data` (§4.2.10), the one extension a `NewSessionTicket` defines.
const EARLY_DATA: u16 = 42;

/// A server's message after the handshake, read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PostHandshake {
    /// A well-formed `NewSessionTicket`. This client resumes no session,
    /// so the ticket is dropped.
    Ticket,
    /// A `KeyUpdate`; `true` when the server asks for one in return
    /// (`update_requested`).
    KeyUpdate(bool),
}

/// Reads one handshake message (header included) received once the
/// handshake is complete.
///
/// - `NewSessionTicket` (§4.6.1): `ticket_lifetime`, `ticket_age_add`,
///   `ticket_nonce<0..255>`, `ticket<1..2^16-1>` and the extensions, all
///   checked for form: an empty ticket or a malformed `early_data` is a
///   `decode_error`; an extension listed twice or one this crate knows
///   from other messages is an `illegal_parameter` (§4.2); others are
///   ignored, as §4.6.1 asks.
/// - `KeyUpdate` (§4.6.3): one byte, 0 or 1; another length is a
///   `decode_error`, another value an `illegal_parameter`.
/// - `CertificateRequest` (§4.6.2): the client never sends
///   `post_handshake_auth`, so the message is an `unexpected_message`, as
///   is any other type.
pub(super) fn read(message: &[u8]) -> Result<PostHandshake, Error> {
    let mut r = Reader::new(message);
    let msg_type = r.read_u8()?;
    let body = r.read_u24_prefixed()?;
    r.finish()?;
    match msg_type {
        NEW_SESSION_TICKET => read_ticket(body).map(|()| PostHandshake::Ticket),
        KEY_UPDATE => match body {
            [0] => Ok(PostHandshake::KeyUpdate(false)),
            [1] => Ok(PostHandshake::KeyUpdate(true)),
            [_] => Err(Error::IllegalParameter),
            _ => Err(Error::DecodeError),
        },
        // the client did not send post_handshake_auth (§4.6.2)
        CERTIFICATE_REQUEST => Err(Error::UnexpectedMessage),
        _ => Err(Error::UnexpectedMessage),
    }
}

fn read_ticket(body: &[u8]) -> Result<(), Error> {
    let mut r = Reader::new(body);
    // ticket_lifetime and ticket_age_add
    r.read_bytes(8)?;
    r.read_u8_prefixed()?;
    if r.read_u16_prefixed()?.is_empty() {
        return Err(Error::DecodeError);
    }
    let block = r.read_u16_prefixed()?;
    r.finish()?;

    // the types seen so far, for refusing repeats without storage; every
    // type this crate acts on here is below 64, and a repeat of a higher
    // type, which no check here reads, goes unnoticed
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
            // max_early_data_size; this client sends no early data
            EARLY_DATA if data.len() != 4 => return Err(Error::DecodeError),
            ext::SERVER_NAME
            | ext::SUPPORTED_GROUPS
            | ext::SIGNATURE_ALGORITHMS
            | ext::ALPN
            | ext::RECORD_SIZE_LIMIT
            | ext::SUPPORTED_VERSIONS
            | ext::COOKIE
            | ext::KEY_SHARE => return Err(Error::IllegalParameter),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
