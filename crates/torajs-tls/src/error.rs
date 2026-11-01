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
        })
    }
}

impl core::error::Error for Error {}
