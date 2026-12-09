//! The error type shared by every module of the crate.

use core::fmt;

/// Why an input was rejected.
///
/// New variants are added as the crate grows, so matching on this type
/// needs a wildcard arm.
///
/// ```
/// use torajs_x509::{Error, UnixTime};
///
/// let err = UnixTime::from_utc_time(b"491231235960Z").unwrap_err();
/// assert_eq!(err, Error::BadDerTime);
/// assert_eq!(err.to_string(), "invalid DER time value");
/// let retry = match err {
///     Error::CertExpired | Error::CertNotValidYet => true,
///     _ => false,
/// };
/// assert!(!retry);
/// ```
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
    /// An authority key identifier extension marked critical, which RFC
    /// 5280 §4.2.1.1 forbids.
    CriticalAuthorityKeyIdentifier,
    /// A subject key identifier extension marked critical, which RFC 5280
    /// §4.2.1.2 forbids.
    CriticalSubjectKeyIdentifier,
    /// The extensions are malformed as a whole: an extension under
    /// `id-ce` or `id-pe` appearing twice (RFC 5280 §4.2).
    MalformedExtensions,
    /// An extended key usage extension with no key purpose (RFC 5280
    /// §4.2.1.12 requires at least one).
    EmptyEkuExtension,
    /// A string given as a server name is neither an IP address literal
    /// nor a valid DNS name (see [`DnsName`](crate::DnsName)).
    InvalidDnsName,
    /// The certificate does not name the server (RFC 9525 §6).
    CertNotValidForName,
    /// A `dNSName` entry of a certificate is not a valid DNS name, where
    /// name constraints need to compare it.
    MalformedDnsIdentifier,
    /// A name constraints extension breaks RFC 5280 §4.2.1.10: no
    /// subtree list, an empty one, `minimum` or `maximum` present, a
    /// malformed `dNSName` base, or an `iPAddress` base whose mask is not
    /// a CIDR prefix.
    MalformedNameConstraint,
    /// A name of a certificate falls outside the permitted subtrees or
    /// inside the excluded subtrees of a name constraint, or is of a type
    /// the crate cannot compare with a constraint of the same type.
    NameConstraintViolation,
    /// Name constraint checking used up its comparison budget.
    MaximumNameConstraintComparisonsExceeded,
    /// No path leads from the certificate to a trust anchor: no anchor or
    /// intermediate certificate has the issuer's name as its subject.
    UnknownIssuer,
    /// The current time is after a certificate's `notAfter`.
    CertExpired,
    /// The current time is before a certificate's `notBefore`.
    CertNotValidYet,
    /// A certificate that issued another one in the path is not a CA
    /// certificate: it has no basic constraints extension, or `cA` is not
    /// set (RFC 5280 §6.1.4 (k)).
    EndEntityUsedAsCa,
    /// A certificate that issued another one in the path, or one loaded as
    /// a trusted root, has a key usage extension without `keyCertSign`
    /// (RFC 5280 §6.1.4 (n)).
    IssuerNotCertSigner,
    /// A certificate loaded as a trusted root has no basic constraints
    /// extension (RFC 5280 §4.2.1.9 requires it in CA certificates).
    RootMissingBasicConstraints,
    /// A certificate loaded as a trusted root has basic constraints without
    /// `cA` set.
    RootNotCa,
    /// A certificate in the path has an extended key usage extension
    /// without the purpose validated for: `id-kp-serverAuth` for a server
    /// certificate, `id-kp-clientAuth` for a client certificate,
    /// `id-kp-timeStamping` for a time-stamping certificate, and for a
    /// document-signing certificate one of the purposes listed by
    /// [`Verifier::verify_document_signing_cert`](crate::Verifier::verify_document_signing_cert).
    /// For a time-stamping certificate, an end entity without the extension
    /// gives this error too.
    RequiredEkuNotFound,
    /// The extended key usage of a time-stamping certificate lists more
    /// than the one key purpose, `id-kp-timeStamping`, that RFC 3161 §2.3
    /// allows.
    UnexpectedEkuPurpose,
    /// The extended key usage extension of a time-stamping certificate is
    /// not marked critical, as RFC 3161 §2.3 requires.
    ///
    /// [`Verifier::verify_time_stamping_cert`](crate::Verifier::verify_time_stamping_cert)
    /// returns it only once every other check has passed: path building
    /// and signatures, the validity of each certificate, name constraints,
    /// the budget, and an end-entity extended key usage of
    /// `id-kp-timeStamping` alone. Marking the extension critical, with
    /// nothing else changed, would make the verification succeed.
    EkuNotCritical,
    /// More intermediate certificates follow a CA certificate in the path
    /// than its `pathLenConstraint` allows (RFC 5280 §4.2.1.9).
    PathLenConstraintViolated,
    /// Every path from the certificate to a trust anchor is longer than the
    /// verifier's maximum depth.
    MaximumPathDepthExceeded,
    /// Path building used up its budget of signature verifications.
    MaximumSignatureChecksExceeded,
    /// Path building used up its budget of steps.
    MaximumPathBuildCallsExceeded,
    /// A PKCS #8 private key whose algorithm, curve or algorithm
    /// parameters the crate does not read (see
    /// [`pkcs8`](crate::pkcs8)).
    UnsupportedPrivateKeyAlgorithm,
    /// A PKCS #8 private key, or the key structure inside it, whose
    /// `version` is not one its specification defines.
    UnsupportedPrivateKeyVersion,
    /// An RSA private key with more than two primes (`RSAPrivateKey`
    /// version 1, RFC 8017 §A.1.2).
    MultiPrimeRsaPrivateKey,
    /// An `ECPrivateKey` whose `parameters` name a different curve from
    /// the PKCS #8 `privateKeyAlgorithm` (RFC 5915 §3).
    PrivateKeyCurveMismatch,
    /// A private key value outside what its type allows: an
    /// elliptic-curve scalar of the wrong length, zero or not below the
    /// group order, or an RSA component that is zero.
    InvalidPrivateKey,
    /// A public key carried next to a private key is not the private
    /// key's public key.
    PublicKeyMismatch,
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
            Error::CriticalAuthorityKeyIdentifier => "critical authority key identifier extension",
            Error::CriticalSubjectKeyIdentifier => "critical subject key identifier extension",
            Error::MalformedExtensions => "malformed certificate extensions",
            Error::EmptyEkuExtension => "empty extended key usage extension",
            Error::InvalidDnsName => "invalid DNS name",
            Error::CertNotValidForName => "certificate is not valid for the server name",
            Error::MalformedDnsIdentifier => "malformed DNS name in a certificate",
            Error::MalformedNameConstraint => "malformed name constraints extension",
            Error::NameConstraintViolation => "name constraint violation",
            Error::MaximumNameConstraintComparisonsExceeded => {
                "too many name constraint comparisons"
            }
            Error::UnknownIssuer => "unknown issuer",
            Error::CertExpired => "certificate expired",
            Error::CertNotValidYet => "certificate not valid yet",
            Error::EndEntityUsedAsCa => "end-entity certificate used as a CA certificate",
            Error::IssuerNotCertSigner => "issuer key usage does not allow certificate signing",
            Error::RootMissingBasicConstraints => "trusted root has no basic constraints extension",
            Error::RootNotCa => "trusted root is not a CA certificate",
            Error::RequiredEkuNotFound => "extended key usage does not allow the required purpose",
            Error::UnexpectedEkuPurpose => "extended key usage lists an unexpected purpose",
            Error::EkuNotCritical => "extended key usage extension is not critical",
            Error::PathLenConstraintViolated => "path length constraint violated",
            Error::MaximumPathDepthExceeded => "maximum path depth exceeded",
            Error::MaximumSignatureChecksExceeded => "too many signature checks",
            Error::MaximumPathBuildCallsExceeded => "too many path building steps",
            Error::UnsupportedPrivateKeyAlgorithm => "unsupported private key algorithm",
            Error::UnsupportedPrivateKeyVersion => "unsupported private key version",
            Error::MultiPrimeRsaPrivateKey => "multi-prime RSA private key",
            Error::PrivateKeyCurveMismatch => {
                "private key curve differs from the private key algorithm"
            }
            Error::InvalidPrivateKey => "invalid private key value",
            Error::PublicKeyMismatch => "public key does not match the private key",
        })
    }
}

impl core::error::Error for Error {}
