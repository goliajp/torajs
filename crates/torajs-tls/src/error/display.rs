//! How an [`Error`] reads, and the error it wraps.

use core::fmt;

use super::Error;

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
            Error::HandshakeMessageTooLarge => {
                "peer handshake message too long for the receive buffer"
            }
            Error::UnsupportedExtension => "peer sent an extension that was not asked for",
            Error::MissingExtension => "peer message lacks a required extension",
            Error::ProtocolVersion => "peer speaks no protocol version this side does",
            Error::InappropriateFallback => "client fell back to an older version than it supports",
            Error::Downgrade => "server hello carries the TLS 1.3 downgrade sentinel",
            Error::ExtendedMasterSecretRequired => {
                "TLS 1.2 server hello lacks extended_master_secret"
            }
            Error::BadRenegotiationInfo => "TLS 1.2 server hello renegotiation_info is not empty",
            Error::Certificate(_) => "peer certificate refused",
            Error::CertificateRejected(_) => "peer certificate refused by the verifier",
            Error::UnsupportedCertificate => "peer certificate cannot authenticate the connection",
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
