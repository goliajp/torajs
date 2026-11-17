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
    /// must fill its input (RFC 8446 §6.2 `decode_error`); also a field
    /// whose content the syntax does not allow there, such as an empty
    /// list or a non-empty `certificate_request_context` in a
    /// `CertificateRequest` during the handshake (§4.3.2).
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
    /// record layer allows; also an exporter label or output longer than
    /// `HkdfLabel` or HKDF allows (§7.5).
    MessageTooLong,
    /// A buffer given by the caller is too small for what has to be
    /// written into it; for the receive buffer of a client or server
    /// connection, too small for a record together with the part of a
    /// handshake message that came before it.
    BufferTooSmall,
    /// A server name that cannot go in `server_name` (RFC 6066 §3); or,
    /// in a [`ServerCheck`](crate::client::ServerCheck), no name to check
    /// the server's certificate for, or one other than the name sent in
    /// `server_name`.
    InvalidServerName,
    /// A configuration that cannot be used: an empty list of cipher
    /// suites, groups or signature schemes, an item listed twice, a list
    /// of signature schemes none of which a `CertificateVerify` may use, a bad
    /// ALPN protocol name, or an ALPN list longer than its two-byte length
    /// prefix holds; for a server, also a private key that does not parse
    /// or is of a kind this crate cannot sign with, or a certificate chain
    /// that is empty, too long for its `Certificate` message, or whose
    /// end-entity certificate does not parse or carries another key.
    InvalidConfig,
    /// The caller's entropy source failed.
    EntropyFailed,
    /// A handshake message that may not come at this point: a message
    /// other than the one the handshake expects next, a second
    /// `HelloRetryRequest` (§4.1.4), or any message after the handshake
    /// failed.
    UnexpectedMessage,
    /// A field of the peer's message holds a value the protocol forbids
    /// there. In a `ClientHello` (§4.1.2, §4.2): a compression method
    /// other than null alone, an extension listed twice,
    /// `pre_shared_key` not last, a key share listed twice or for a group
    /// not in `supported_groups`, an invalid key share, a
    /// `record_size_limit` below 64; in a second `ClientHello`, a cipher
    /// suite or key share other than the `HelloRetryRequest` asked for, or
    /// `early_data`. In a server's message (§4.1.3, §4.1.4, §4.2): a `legacy_session_id_echo` other than
    /// the one sent, a cipher suite or group that was not offered, a
    /// `HelloRetryRequest` that would not change the `ClientHello`, a
    /// malformed or invalid key share, a non-null compression method, a
    /// version other than TLS 1.3 in `supported_versions`, an extension
    /// listed twice, an extension defined for other messages, an ALPN
    /// answer that is not exactly one offered protocol, a
    /// `record_size_limit` below 64, a non-empty
    /// `certificate_request_context` in the server's `Certificate`, or a
    /// `CertificateVerify` scheme that was not offered, is PKCS #1 v1.5,
    /// or does not fit the key (§4.3.1, §4.4.2, §4.4.3). In a client's
    /// `Certificate` or `CertificateVerify`: a non-empty
    /// `certificate_request_context`, or a scheme that was not requested,
    /// is PKCS #1 v1.5, or does not fit the key.
    IllegalParameter,
    /// A server's message carries an extension the client did not offer
    /// (§4.2), or an entry of a client's `Certificate` carries one the
    /// server did not ask for.
    UnsupportedExtension,
    /// A `ServerHello` without a `key_share`, which a client that offers
    /// no pre-shared key needs (§4.2.8, §9.2), a `CertificateRequest`
    /// without `signature_algorithms` (§4.3.2), or a `ClientHello` without
    /// `supported_groups`, `key_share` or `signature_algorithms`, which a
    /// server that authenticates with a certificate and accepts no
    /// pre-shared key needs (§9.2).
    MissingExtension,
    /// The peer speaks TLS 1.2 or earlier only: a `ServerHello` without
    /// `supported_versions`, or a `ClientHello` whose `supported_versions`
    /// is missing or does not list TLS 1.3 (§4.2.1). This crate speaks
    /// only TLS 1.3.
    ProtocolVersion,
    /// A `ClientHello` that does not offer TLS 1.3 yet carries
    /// `TLS_FALLBACK_SCSV`: the client retried with a lower version than
    /// it supports, while the server supports a higher one (RFC 7507 §3).
    InappropriateFallback,
    /// A `ServerHello` for TLS 1.2 or earlier whose `Random` ends with the
    /// downgrade sentinel of §4.1.3: something between client and server
    /// removed TLS 1.3 from the offer.
    Downgrade,
    /// The peer's certificate does not parse, or the certificate verifier
    /// ([`ServerCertVerifier`](crate::client::ServerCertVerifier) or
    /// [`ClientCertVerifier`](crate::server::ClientCertVerifier)) refused
    /// the chain with an X.509 error (§4.4.2); the value says why.
    Certificate(torajs_x509::Error),
    /// The certificate verifier refused the peer's chain for a reason of
    /// its own and named the alert, which this value holds (see
    /// [`Rejection::with_alert`](crate::Rejection::with_alert)).
    CertificateRejected(AlertDescription),
    /// The peer's end-entity certificate cannot authenticate it here: its
    /// key is neither ECDSA on P-256 or P-384 nor RSA,
    /// is an RSA key under the configured floor or over 4096 bits, or
    /// its key usage lacks `digitalSignature`; or the `Certificate`
    /// message holds more certificates than this crate keeps.
    UnsupportedCertificate,
    /// The peer's `CertificateVerify` signature does not verify
    /// (§4.4.3).
    BadSignature,
    /// The client sent an empty `Certificate` to a server that requires
    /// one (§4.4.2.4).
    CertificateRequired,
    /// The key schedule's hash is not the hash of the negotiated cipher
    /// suite: the caller made the handshake state for the wrong hash, or
    /// a server's transcript for client authentication is under another
    /// hash than its state.
    HashMismatch,
    /// A server has nothing in common with the client's `ClientHello`: no
    /// cipher suite, no group, or no signature scheme its key can sign
    /// with (§4.1.1).
    HandshakeFailure,
    /// A server offers ALPN protocols, and the client's
    /// `application_layer_protocol_negotiation` lists none of them (RFC
    /// 7301 §3.2).
    NoApplicationProtocol,
    /// A server's private key could not sign its `CertificateVerify`: the
    /// RSA signature failed its check against the public key, a sign of a
    /// hardware or memory fault (§4.4.3).
    SigningFailed,
    /// The peer sent an error alert (§6.2), which ends the connection, or
    /// a `close_notify` before the handshake completed (§6.1).
    PeerAlert(AlertDescription),
    /// A call the connection's state or buffers do not allow: more bytes
    /// acknowledged than were offered, application data or a `KeyUpdate`
    /// before the handshake completes or after `close_notify`, or
    /// [`Connection::encrypt_in_place`](crate::client::Connection::encrypt_in_place)
    /// without a preceding
    /// [`write_plain`](crate::client::Connection::write_plain). The
    /// connection is left as it was.
    InvalidCall,
}

impl Error {
    /// The alert to send to the peer for this error, if any.
    ///
    /// Errors caused by the caller ([`Error::MessageTooLong`],
    /// [`Error::BufferTooSmall`], [`Error::HashMismatch`]) map to
    /// `internal_error`, as does [`Error::SigningFailed`];
    /// [`Error::SequenceExhausted`] maps to `None`, and so do the errors
    /// that come before any message is sent ([`Error::InvalidServerName`],
    /// [`Error::InvalidConfig`], [`Error::EntropyFailed`]), an alert
    /// received from the peer ([`Error::PeerAlert`], answered by no alert,
    /// §6.2), and [`Error::InvalidCall`], which leaves the connection as it
    /// was. When
    /// [`RecordCipher::seal`](crate::record::RecordCipher::seal) refuses a
    /// record with [`Error::UnexpectedContentType`] or
    /// [`Error::EmptyFragment`], the caller broke the rule, and the alert
    /// names the rule.
    ///
    /// [`Error::CertificateRejected`] maps to the alert it holds. For
    /// [`Error::Certificate`]: `certificate_expired` for a
    /// certificate outside its validity period, `unknown_ca` when no path
    /// leads to a trust anchor, `unsupported_certificate` for an
    /// algorithm, key, version, critical extension or key purpose the
    /// verifier does not accept, `certificate_unknown` when path building
    /// runs out of its budget or depth, and `bad_certificate` otherwise.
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
            | Error::EntropyFailed
            | Error::PeerAlert(_)
            | Error::InvalidCall => return None,
            Error::MessageTooLong | Error::BufferTooSmall | Error::HashMismatch => {
                AlertDescription::InternalError
            }
            Error::UnexpectedMessage => AlertDescription::UnexpectedMessage,
            Error::IllegalParameter | Error::Downgrade => AlertDescription::IllegalParameter,
            Error::UnsupportedExtension => AlertDescription::UnsupportedExtension,
            Error::MissingExtension => AlertDescription::MissingExtension,
            Error::ProtocolVersion => AlertDescription::ProtocolVersion,
            Error::InappropriateFallback => AlertDescription::InappropriateFallback,
            Error::Certificate(e) => certificate_alert(*e),
            Error::CertificateRejected(alert) => *alert,
            Error::UnsupportedCertificate => AlertDescription::UnsupportedCertificate,
            Error::BadSignature => AlertDescription::DecryptError,
            Error::CertificateRequired => AlertDescription::CertificateRequired,
            Error::HandshakeFailure => AlertDescription::HandshakeFailure,
            Error::NoApplicationProtocol => AlertDescription::NoApplicationProtocol,
            Error::SigningFailed => AlertDescription::InternalError,
        })
    }
}

pub(crate) const fn certificate_alert(error: torajs_x509::Error) -> AlertDescription {
    use torajs_x509::Error as X;
    match error {
        X::CertExpired | X::CertNotValidYet => AlertDescription::CertificateExpired,
        X::UnknownIssuer => AlertDescription::UnknownCa,
        X::UnsupportedSignatureAlgorithm
        | X::UnsupportedPublicKey
        | X::UnsupportedSignatureAlgorithmForPublicKey
        | X::UnsupportedCertVersion
        | X::UnsupportedCriticalExtension
        | X::RequiredEkuNotFound => AlertDescription::UnsupportedCertificate,
        X::MaximumPathDepthExceeded
        | X::MaximumSignatureChecksExceeded
        | X::MaximumPathBuildCallsExceeded
        | X::MaximumNameConstraintComparisonsExceeded => AlertDescription::CertificateUnknown,
        _ => AlertDescription::BadCertificate,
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
            Error::InvalidServerName => {
                "server name not allowed in server_name, or not the name sent"
            }
            Error::InvalidConfig => "configuration cannot be used",
            Error::EntropyFailed => "entropy source failed",
            Error::UnexpectedMessage => "handshake message not allowed here",
            Error::IllegalParameter => "peer message field holds a forbidden value",
            Error::UnsupportedExtension => "peer sent an extension that was not asked for",
            Error::MissingExtension => "peer message lacks a required extension",
            Error::ProtocolVersion => "peer does not speak TLS 1.3",
            Error::InappropriateFallback => "client fell back to an older version than it supports",
            Error::Downgrade => "server hello carries the TLS 1.3 downgrade sentinel",
            Error::Certificate(_) => "peer certificate refused",
            Error::CertificateRejected(_) => "peer certificate refused by the verifier",
            Error::UnsupportedCertificate => "peer certificate cannot authenticate TLS 1.3",
            Error::BadSignature => "certificate verify signature does not verify",
            Error::CertificateRequired => "peer sent no certificate where one is required",
            Error::HashMismatch => "key schedule hash differs from the cipher suite's",
            Error::HandshakeFailure => "no cipher suite, group or signature scheme in common",
            Error::NoApplicationProtocol => "no ALPN protocol in common",
            Error::SigningFailed => "private key failed to sign",
            Error::PeerAlert(_) => "peer sent an alert that ends the connection",
            Error::InvalidCall => "call not allowed in the connection's state",
        })
    }
}

impl core::error::Error for Error {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Error::Certificate(e) => Some(e),
            _ => None,
        }
    }
}
