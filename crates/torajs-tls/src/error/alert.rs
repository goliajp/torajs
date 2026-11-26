//! The alert to send for an [`Error`].

use super::Error;
use crate::alert::AlertDescription;

impl Error {
    /// The alert to send to the peer for this error, if any.
    ///
    /// Errors caused by the caller ([`Error::MessageTooLong`],
    /// [`Error::BufferTooSmall`], [`Error::HashMismatch`]) map to
    /// `internal_error`, as does [`Error::SigningFailed`];
    /// [`Error::HandshakeMessageTooLarge`], caused by the length of the
    /// peer's message, maps to `illegal_parameter`;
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
            Error::IllegalParameter | Error::Downgrade | Error::HandshakeMessageTooLarge => {
                AlertDescription::IllegalParameter
            }
            Error::UnsupportedExtension => AlertDescription::UnsupportedExtension,
            Error::MissingExtension => AlertDescription::MissingExtension,
            Error::ProtocolVersion => AlertDescription::ProtocolVersion,
            Error::InappropriateFallback => AlertDescription::InappropriateFallback,
            Error::Certificate(e) => certificate_alert(*e),
            Error::CertificateRejected(alert) => *alert,
            Error::UnsupportedCertificate => AlertDescription::UnsupportedCertificate,
            Error::BadSignature => AlertDescription::DecryptError,
            Error::CertificateRequired => AlertDescription::CertificateRequired,
            Error::HandshakeFailure
            | Error::ExtendedMasterSecretRequired
            | Error::BadRenegotiationInfo => AlertDescription::HandshakeFailure,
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
