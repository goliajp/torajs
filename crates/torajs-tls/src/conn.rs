//! What the client and the server connection share: the two buffers
//! they borrow, the dummy `change_cipher_spec` record, the closing state
//! of the sending side, its own `KeyUpdate`, when a record key is worn
//! out, how long the content of a sent record may be, how long a
//! handshake message may be, and how the peer's
//! `Certificate` and `CertificateVerify` are read and what a
//! `CertificateVerify` signature covers.

mod buffers;
pub(crate) mod cert_verify;
pub(crate) mod certificate;
mod key_update;
mod protection;
pub(crate) mod rng;

pub(crate) use buffers::{RecvBuf, SendBuf};
pub(crate) use key_update::KeyUpdates;
pub(crate) use protection::{Protect, Protection};

use torajs_crypto::aead::TAG_LEN;

use crate::client::MAX_RECORD_SIZE_LIMIT;
use crate::codec::Reader;
use crate::error::Error;
use crate::record::{AeadAlgorithm, HEADER_LEN, MAX_PLAINTEXT_LEN, RecordCipher};

/// The least content a caller may cap its records at: the smallest
/// `max_fragment_length` of RFC 6066 §4, and the least OpenSSL's
/// `SSL_set_max_send_fragment` takes.
pub(crate) const MIN_SEND_FRAGMENT: usize = 512;

/// The cap of a connection whose caller set none: the most a record
/// holds (§5.1).
pub(crate) const DEFAULT_SEND_FRAGMENT: u16 = 1 << 14;

/// The cap a caller set on the content of the records it sends, checked
/// to lie in [`MIN_SEND_FRAGMENT`], 2^14.
pub(crate) fn send_fragment(len: usize) -> Result<u16, Error> {
    if (MIN_SEND_FRAGMENT..=MAX_PLAINTEXT_LEN).contains(&len) {
        u16::try_from(len).map_err(|_| Error::InvalidConfig)
    } else {
        Err(Error::InvalidConfig)
    }
}

/// The longest content of a record the endpoint protects: its own cap,
/// and the peer's `record_size_limit`, at most 2^14 + 1, less the
/// content type byte (RFC 8449 §4), whichever is less.
pub(crate) fn max_content(own: u16, peer_limit: Option<u16>) -> usize {
    let peer = peer_limit.map_or(MAX_PLAINTEXT_LEN, |limit| {
        usize::from(limit.min(MAX_RECORD_SIZE_LIMIT)) - 1
    });
    peer.min(usize::from(own))
}

/// [`max_content`] for TLS 1.2, where the peer's `record_size_limit`
/// bounds the content itself, at most 2^14 (RFC 8449 §4): no inner
/// content type byte is taken off.
pub(crate) fn max_content12(own: u16, peer_limit: Option<u16>) -> usize {
    let peer = peer_limit.map_or(MAX_PLAINTEXT_LEN, |limit| {
        usize::from(limit).min(MAX_PLAINTEXT_LEN)
    });
    peer.min(usize::from(own))
}

/// The endpoint's own `close_notify` (§6.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Closing {
    Open,
    /// Asked for, not written yet.
    Due,
    Sent,
}

/// The unprotected `change_cipher_spec` record: type 20, version 0x0303,
/// length 1, the byte 1.
pub(crate) const CCS_RECORD: [u8; 6] = [20, 3, 3, 0, 1, 1];

/// Whether a key that has protected `seq` records must be replaced before
/// the next one: §5.5 allows 2^24.5 full-size records under one AES-GCM
/// key, taken here as 2^24; ChaCha20-Poly1305 is limited only by the
/// sequence number, of which 2^64 - 1 is never used (§5.3). The last
/// record under a key is the `KeyUpdate` that replaces it.
pub(crate) fn key_worn_out(cipher: &RecordCipher, aead: AeadAlgorithm) -> bool {
    worn_out_at(cipher.sequence_number(), aead)
}

/// [`key_worn_out`] for a key whose next record has sequence number
/// `seq`.
pub(crate) const fn worn_out_at(seq: u64, aead: AeadAlgorithm) -> bool {
    let limit = match aead {
        AeadAlgorithm::Aes128Gcm | AeadAlgorithm::Aes256Gcm => 1 << 24,
        AeadAlgorithm::ChaCha20Poly1305 => u64::MAX,
    };
    seq >= limit - 1
}

/// The body of a handshake message of type `msg_type`.
pub(crate) fn message_body(message: &[u8], msg_type: u8) -> Result<&[u8], Error> {
    let mut r = Reader::new(message);
    if r.read_u8()? != msg_type {
        return Err(Error::UnexpectedMessage);
    }
    let body = r.read_u24_prefixed()?;
    r.finish()?;
    Ok(body)
}

/// The longest body RFC 8446 §4 lets a handshake message of `msg_type`
/// have, every vector at its ceiling; `None` for `certificate`, whose
/// syntax allows more than the 2^24 - 1 of the length field, and for
/// any other type, which the handshake has refused by then.
pub(crate) const fn max_body_len(msg_type: u8) -> Option<usize> {
    Some(match msg_type {
        // client_hello: legacy_version, random, legacy_session_id<0..32>,
        // cipher_suites<2..2^16-2>, legacy_compression_methods<1..2^8-1>,
        // extensions<8..2^16-1> (§4.1.2)
        1 => 2 + 32 + (1 + 32) + (2 + 0xfffe) + (1 + 0xff) + (2 + 0xffff),
        // server_hello: legacy_version, random, legacy_session_id_echo<0..32>,
        // cipher_suite, legacy_compression_method, extensions<6..2^16-1>
        // (§4.1.3)
        2 => 2 + 32 + (1 + 32) + 2 + 1 + (2 + 0xffff),
        // new_session_ticket: ticket_lifetime, ticket_age_add,
        // ticket_nonce<0..255>, ticket<1..2^16-1>, extensions<0..2^16-2>
        // (§4.6.1)
        4 => 4 + 4 + (1 + 0xff) + (2 + 0xffff) + (2 + 0xfffe),
        // end_of_early_data: empty (§4.5)
        5 => 0,
        // encrypted_extensions: extensions<0..2^16-1> (§4.3.1)
        8 => 2 + 0xffff,
        // certificate_request: certificate_request_context<0..2^8-1>,
        // extensions<2..2^16-1> (§4.3.2)
        13 => (1 + 0xff) + (2 + 0xffff),
        // certificate_verify: algorithm, signature<0..2^16-1> (§4.4.3)
        15 => 2 + (2 + 0xffff),
        // finished: verify_data[Hash.length] (§4.4.4), 48 bytes for
        // SHA-384, the longest hash of a TLS 1.3 cipher suite
        20 => 48,
        // key_update: request_update (§4.6.3)
        24 => 1,
        _ => return None,
    })
}

/// Refuses the incomplete handshake message at the start of `pending`
/// as soon as its header has come, rather than once the receive buffer
/// is full, checking in this order: a type `takes` refuses at this point
/// of the handshake is an `unexpected_message` (§4); a length longer
/// than its type allows a `decode_error` (§6); a message longer than
/// `room` cannot come in whatever records the peer divides it into.
///
/// `room` is [`message_room`] of the receive buffer: a longer message
/// cannot fit even with its last part alone in the last record.
pub(crate) fn check_partial_message(
    pending: &[u8],
    takes: impl FnOnce(u8) -> bool,
    room: usize,
) -> Result<(), Error> {
    check_partial_message_with(pending, takes, max_body_len, room)
}

/// [`check_partial_message`] with the longest body of each type given by
/// `max_body_len`, for a protocol version other than TLS 1.3.
pub(crate) fn check_partial_message_with(
    pending: &[u8],
    takes: impl FnOnce(u8) -> bool,
    max_body_len: fn(u8) -> Option<usize>,
    room: usize,
) -> Result<(), Error> {
    let &[msg_type, a, b, c, ..] = pending else {
        return Ok(());
    };
    if !takes(msg_type) {
        return Err(Error::UnexpectedMessage);
    }
    let len = (usize::from(a) << 16) | (usize::from(b) << 8) | usize::from(c);
    match max_body_len(msg_type) {
        Some(max) if len > max => Err(Error::DecodeError),
        _ if HANDSHAKE_HEADER_LEN + len > room => Err(Error::HandshakeMessageTooLarge),
        _ => Ok(()),
    }
}

/// The type and the length of a handshake message.
const HANDSHAKE_HEADER_LEN: usize = 4;

/// The longest handshake message, header included, that a receive buffer
/// of `buf_len` bytes can take: the record that brings its last part
/// starts right after the parts before it, and holds that part, its
/// header and, when `protected`, the inner content type and the tag.
pub(crate) const fn message_room(buf_len: usize, protected: bool) -> usize {
    let overhead = if protected { 1 + TAG_LEN } else { 0 };
    message_room_with(buf_len, HEADER_LEN + overhead)
}

/// [`message_room`] for records whose length exceeds their content by
/// `overhead` bytes, the header included.
pub(crate) const fn message_room_with(buf_len: usize, overhead: usize) -> usize {
    buf_len - overhead
}

/// The error for a record that does not fit in the receive buffer after
/// the `hs` bytes of a handshake message before it. While the message's
/// header is incomplete its length is unknown, and only a buffer close
/// to [`MIN_BUFFER_LEN`](crate::record::MIN_BUFFER_LEN) leaves no room
/// for a record after three bytes: the caller's buffer is too small.
pub(crate) const fn no_room(hs: usize) -> Error {
    if hs < HANDSHAKE_HEADER_LEN {
        Error::BufferTooSmall
    } else {
        Error::HandshakeMessageTooLarge
    }
}
