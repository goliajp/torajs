//! The error type shared by every module of the crate.

use core::fmt;

/// Why an input was rejected.
///
/// New variants are added as the crate grows, so matching on this type
/// needs a wildcard arm.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Error {
    /// The input is not valid DER: a malformed tag or length, a length past
    /// the end of the input, a non-minimal encoding, an unexpected tag, or a
    /// value outside what its type allows.
    BadDer,
    /// A UTCTime or GeneralizedTime value is malformed or names a moment
    /// before 1970-01-01T00:00:00Z.
    BadDerTime,
    /// Bytes are left over after a value that must fill its input.
    TrailingData,
    /// A signature algorithm, or its parameters, outside the set the crate
    /// verifies with (see [`verify_signature`](crate::verify_signature)).
    UnsupportedSignatureAlgorithm,
    /// A `SubjectPublicKeyInfo` whose key type, curve, parameters or size
    /// the crate does not verify with, or whose key value is not a valid
    /// key of its type (a point off the curve, an even RSA modulus).
    UnsupportedPublicKey,
    /// The signature algorithm does not apply to the public key: ECDSA
    /// with an RSA key, or RSA with an elliptic-curve key.
    UnsupportedSignatureAlgorithmForPublicKey,
    /// The signature is malformed or does not verify under the public key.
    InvalidSignatureForPublicKey,
    /// A certificate whose version is not 3. TLS 1.3 requires X.509v3
    /// (RFC 8446 §4.4.2.2).
    UnsupportedCertVersion,
    /// The `signature` field inside `tbsCertificate` differs from the
    /// outer `signatureAlgorithm` (RFC 5280 §4.1.1.2).
    SignatureAlgorithmMismatch,
    /// An extension marked critical that the crate does not process
    /// (RFC 5280 §4.2).
    UnsupportedCriticalExtension,
    /// The extensions are malformed as a whole: an extension under
    /// `id-ce` or `id-pe` appearing twice (RFC 5280 §4.2).
    MalformedExtensions,
    /// An extended key usage extension with no key purpose (RFC 5280
    /// §4.2.1.12 requires at least one).
    EmptyEkuExtension,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::BadDer => "invalid DER encoding",
            Error::BadDerTime => "invalid DER time value",
            Error::TrailingData => "trailing data after a DER value",
            Error::UnsupportedSignatureAlgorithm => "unsupported signature algorithm",
            Error::UnsupportedPublicKey => "unsupported or invalid public key",
            Error::UnsupportedSignatureAlgorithmForPublicKey => {
                "signature algorithm does not apply to the public key"
            }
            Error::InvalidSignatureForPublicKey => "invalid signature for the public key",
            Error::UnsupportedCertVersion => "unsupported certificate version",
            Error::SignatureAlgorithmMismatch => {
                "inner and outer signature algorithms of the certificate differ"
            }
            Error::UnsupportedCriticalExtension => "unsupported critical extension",
            Error::MalformedExtensions => "malformed certificate extensions",
            Error::EmptyEkuExtension => "empty extended key usage extension",
        })
    }
}

impl core::error::Error for Error {}
