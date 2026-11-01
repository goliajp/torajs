//! The error type shared by every module of the crate.

use core::fmt;

use crate::alert::AlertDescription;

/// Why an operation failed.
///
/// Each variant names one local reason. [`Error::alert`] gives the alert
/// to send to the peer before closing the connection, when there is one.
/// New variants are added as the crate grows, so matching on this type
/// needs a wildcard arm.
///
/// ```
/// use torajs_tls::{AlertDescription, Error};
/// use torajs_tls::record::RecordHeader;
///
/// // a record header announcing 2^14 + 257 bytes
/// let err = RecordHeader::parse(&[0x17, 0x03, 0x03, 0x41, 0x01]).unwrap_err();
/// assert_eq!(err, Error::RecordOverflow);
/// assert_eq!(err.alert(), Some(AlertDescription::RecordOverflow));
/// assert_eq!(err.to_string(), "record longer than the protocol allows");
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Error {
    /// A message ends before one of its fields, a length prefix points past
    /// the end of its input, or bytes are left over after a message that
    /// must fill its input (RFC 8446 §6.2 `decode_error`).
    DecodeError,
    /// A record whose content type is unknown, or not allowed where it
    /// appears: a protected record whose outer type is not
    /// `application_data` (§5.2), or a protected `change_cipher_spec`
    /// (§5).
    UnexpectedContentType,
    /// A record longer than RFC 8446 §5.1, §5.2 or §5.4 allows.
    RecordOverflow,
    /// A protected record that fails authentication (§5.2). Which check
    /// failed is not told apart on purpose.
    BadRecordMac,
    /// A decrypted record with no non-zero byte, so no content type
    /// (§5.4).
    MissingContentType,
    /// A handshake or alert record with an empty fragment (§5.1). Only
    /// application data may be empty.
    EmptyFragment,
    /// An unprotected `change_cipher_spec` record whose fragment is not
    /// the single byte 0x01 (§5).
    BadChangeCipherSpec,
    /// The `verify_data` of a received `Finished` message is wrong
    /// (§4.4.4).
    BadFinished,
    /// The sequence number of a record key reached 2^64 - 1 (§5.3). No
    /// further record can be protected or opened under that key; the
    /// connection must be closed without an alert.
    SequenceExhausted,
    /// A message or field to send is longer than its length prefix or the
    /// record layer allows.
    MessageTooLong,
    /// An output buffer given by the caller is too small for what has to
    /// be written into it.
    BufferTooSmall,
    /// A server name that cannot go in `server_name` (RFC 6066 §3).
    InvalidServerName,
    /// A client configuration that cannot be encoded: an empty list of
    /// cipher suites or signature schemes, an item listed twice, a bad
    /// ALPN protocol name, or an ALPN list longer than its two-byte length
    /// prefix holds.
    InvalidConfig,
    /// The caller's entropy source failed.
    EntropyFailed,
    /// A handshake message that may not come at this point: a message
    /// other than `ServerHello` where one is expected, or a second
    /// `HelloRetryRequest` (§4.1.4).
    UnexpectedMessage,
    /// A field of a server's message holds a value the protocol forbids
    /// there (§4.1.3, §4.1.4, §4.2): a `legacy_session_id_echo` other than
    /// the one sent, a cipher suite or group that was not offered, a
    /// `HelloRetryRequest` that would not change the `ClientHello`, a
    /// malformed or invalid key share, a non-null compression method, a
    /// version other than TLS 1.3 in `supported_versions`, an extension listed twice, or an extension
    /// the client sends but that does not belong in this message.
    IllegalParameter,
    /// A server's message carries an extension the client did not offer
    /// (§4.2).
    UnsupportedExtension,
    /// A `ServerHello` without a `key_share`, which a client that offers
    /// no pre-shared key needs (§4.2.8, §9.2).
    MissingExtension,
    /// The server chose TLS 1.2 or earlier: its `ServerHello` has no
    /// `supported_versions` extension (§4.2.1). This crate speaks only
    /// TLS 1.3.
    ProtocolVersion,
    /// A `ServerHello` for TLS 1.2 or earlier whose `Random` ends with the
    /// downgrade sentinel of §4.1.3: something between client and server
    /// removed TLS 1.3 from the offer.
    Downgrade,
}

impl Error {
    /// The alert to send to the peer for this error, if any.
    ///
    /// Errors caused by the caller ([`Error::MessageTooLong`],
    /// [`Error::BufferTooSmall`]) map to `internal_error`;
    /// [`Error::SequenceExhausted`] maps to `None`, and so do the errors
    /// that come before any message is sent ([`Error::InvalidServerName`],
    /// [`Error::InvalidConfig`], [`Error::EntropyFailed`]). When
    /// [`RecordCipher::seal`](crate::record::RecordCipher::seal) refuses a
    /// record with [`Error::UnexpectedContentType`] or
    /// [`Error::EmptyFragment`], the caller broke the rule, and the alert
    /// names the rule.
    #[must_use]
    pub const fn alert(&self) -> Option<AlertDescription> {
        Some(match self {
            Error::DecodeError => AlertDescription::DecodeError,
            Error::UnexpectedContentType
            | Error::MissingContentType
            | Error::EmptyFragment
            | Error::BadChangeCipherSpec => AlertDescription::UnexpectedMessage,
            Error::RecordOverflow => AlertDescription::RecordOverflow,
            Error::BadRecordMac => AlertDescription::BadRecordMac,
            Error::BadFinished => AlertDescription::DecryptError,
            Error::SequenceExhausted
            | Error::InvalidServerName
            | Error::InvalidConfig
            | Error::EntropyFailed => return None,
            Error::MessageTooLong | Error::BufferTooSmall => AlertDescription::InternalError,
            Error::UnexpectedMessage => AlertDescription::UnexpectedMessage,
            Error::IllegalParameter | Error::Downgrade => AlertDescription::IllegalParameter,
            Error::UnsupportedExtension => AlertDescription::UnsupportedExtension,
            Error::MissingExtension => AlertDescription::MissingExtension,
            Error::ProtocolVersion => AlertDescription::ProtocolVersion,
        })
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::DecodeError => "malformed or truncated message",
            Error::UnexpectedContentType => "record content type unknown or not allowed here",
            Error::RecordOverflow => "record longer than the protocol allows",
            Error::BadRecordMac => "record failed authentication",
            Error::MissingContentType => "decrypted record has no content type",
            Error::EmptyFragment => "empty non-application-data record",
            Error::BadChangeCipherSpec => "change_cipher_spec record other than the single byte 1",
            Error::BadFinished => "finished verify_data does not match",
            Error::SequenceExhausted => "record sequence number exhausted",
            Error::MessageTooLong => "message too long for its length field",
            Error::BufferTooSmall => "buffer too small",
            Error::InvalidServerName => "server name not allowed in server_name",
            Error::InvalidConfig => "client configuration cannot be encoded",
            Error::EntropyFailed => "entropy source failed",
            Error::UnexpectedMessage => "handshake message not allowed here",
            Error::IllegalParameter => "server message field holds a forbidden value",
            Error::UnsupportedExtension => "server sent an extension that was not offered",
            Error::MissingExtension => "server hello has no key_share",
            Error::ProtocolVersion => "server chose a version before TLS 1.3",
            Error::Downgrade => "server hello carries the TLS 1.3 downgrade sentinel",
        })
    }
}

impl core::error::Error for Error {}
