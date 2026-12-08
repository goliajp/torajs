//! Certification path building and validation for TLS server and client
//! certificates and document-signing certificates (RFC 5280 §6, RFC 9525).

mod path;
mod search;

use crate::{Budget, Cert, Error, ServerName, TrustAnchor, UnixTime};
pub use path::{Intermediates, VerifiedPath};
use search::{Purpose, check_eku, check_time};

/// Builds and validates certification paths from a server, client or
/// document-signing certificate to one of a set of trust anchors.
///
/// ```
/// use torajs_x509::{Cert, Error, ServerName, TrustAnchor, UnixTime, Verifier};
///
/// fn check(
///     roots: &[TrustAnchor<'_>],
///     leaf: &[u8],
///     intermediates: &[&[u8]],
///     host: &str,
///     now: UnixTime,
/// ) -> Result<usize, Error> {
///     let leaf = Cert::parse(leaf)?;
///     let name = ServerName::try_from(host)?;
///     let path = Verifier::new(roots).verify_server_cert(&leaf, intermediates, &name, now)?;
///     Ok(path.intermediates().len())
/// }
///
/// let now = UnixTime::from_secs(1_700_000_000);
/// assert_eq!(check(&[], &[0x30, 0x00], &[], "example.com", now), Err(Error::BadDer));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Verifier<'t> {
    anchors: &'t [TrustAnchor<'t>],
    budget: Budget,
    max_depth: usize,
}

/// The most intermediate certificates a path can hold, self-issued ones
/// included, whatever [`Verifier::with_max_depth`] allows.
pub const MAX_PATH_INTERMEDIATES: usize = 8;

impl<'t> Verifier<'t> {
    /// A verifier that trusts `anchors`, with [`Budget::default`] and a
    /// maximum depth of 6.
    #[must_use]
    pub const fn new(anchors: &'t [TrustAnchor<'t>]) -> Self {
        Verifier {
            anchors,
            budget: Budget::new(100, 200_000, 250_000),
            max_depth: 6,
        }
    }

    /// Replaces the work limits of each verification.
    #[must_use]
    pub const fn with_budget(mut self, budget: Budget) -> Self {
        self.budget = budget;
        self
    }

    /// Sets the most intermediate certificates a path may contain, not
    /// counting self-issued ones (whose subject equals their issuer), as
    /// RFC 5280 §4.2.1.9 counts for `pathLenConstraint`. Paths never hold
    /// more than [`MAX_PATH_INTERMEDIATES`] intermediates in all.
    #[must_use]
    pub const fn with_max_depth(mut self, max_depth: usize) -> Self {
        self.max_depth = max_depth;
        self
    }

    /// Checks that `leaf` chains to a trust anchor for server
    /// authentication at `now`, then that it names `server_name` (see
    /// [`Cert::verify_is_valid_for_name`]), and returns the path found.
    ///
    /// # Errors
    ///
    /// The errors of [`verify_chain`](Self::verify_chain), then
    /// [`Error::CertNotValidForName`] and the other errors of
    /// [`Cert::verify_is_valid_for_name`].
    pub fn verify_server_cert<'a>(
        &self,
        leaf: &Cert<'a>,
        intermediates: &[&'a [u8]],
        server_name: &ServerName<'_>,
        now: UnixTime,
    ) -> Result<VerifiedPath<'a, 't>, Error> {
        let path = self.verify_chain(leaf, intermediates, now)?;
        leaf.verify_is_valid_for_name(server_name)?;
        Ok(path)
    }

    /// Checks that `leaf` chains to a trust anchor for server
    /// authentication at `now`, without looking at its names, and returns
    /// the path found.
    ///
    /// `intermediates` are DER certificates the peer sent, in any order;
    /// any of them may be used or unused. A malformed one is a refused
    /// candidate at every step: its parse error counts as that
    /// candidate's error. Paths are built depth first, trying anchors
    /// before intermediates, and the first valid one wins. A certificate
    /// issues another when its subject equals the other's issuer byte for
    /// byte.
    ///
    /// The end-entity certificate must be within its validity period and
    /// must list `id-kp-serverAuth` if it has an extended key usage
    /// extension. Its basic constraints and key usage are not read: a CA
    /// certificate, or one with `keyCertSign`, is accepted as the end
    /// entity, as BoringSSL and Go accept it, and whether its key usage
    /// allows `digitalSignature` is for the TLS layer to check. Each
    /// intermediate must be within its validity period and list
    /// `id-kp-serverAuth` if it has extended key usage, and must have
    /// basic constraints with `cA` set, a `pathLenConstraint` (if any) at
    /// least the number of non-self-issued intermediates below it, and
    /// `keyCertSign` if it has key usage. Every signature is verified with
    /// [`verify_signature`](crate::verify_signature). The name constraints
    /// of each intermediate and of the anchor apply to the certificates
    /// below them, except self-issued intermediates (RFC 5280 §6.1.3 (b)).
    ///
    /// # Errors
    ///
    /// - [`Error::CertExpired`], [`Error::CertNotValidYet`] or
    ///   [`Error::RequiredEkuNotFound`] for the end-entity certificate
    ///   itself.
    /// - When no path is valid, the first error met in depth-first order
    ///   that is not [`Error::UnknownIssuer`], or else
    ///   [`Error::UnknownIssuer`]. A candidate issuer that passes its own
    ///   checks but has no issuer above it gives [`Error::UnknownIssuer`]
    ///   too. The other errors are those of a refused candidate, such as
    ///   a parse error of a malformed intermediate,
    ///   [`Error::EndEntityUsedAsCa`],
    ///   [`Error::PathLenConstraintViolated`],
    ///   [`Error::IssuerNotCertSigner`],
    ///   [`Error::MaximumPathDepthExceeded`],
    ///   [`Error::InvalidSignatureForPublicKey`] or
    ///   [`Error::NameConstraintViolation`].
    /// - [`Error::MaximumSignatureChecksExceeded`],
    ///   [`Error::MaximumPathBuildCallsExceeded`] or
    ///   [`Error::MaximumNameConstraintComparisonsExceeded`] as soon as the
    ///   budget runs out.
    pub fn verify_chain<'a>(
        &self,
        leaf: &Cert<'a>,
        intermediates: &[&'a [u8]],
        now: UnixTime,
    ) -> Result<VerifiedPath<'a, 't>, Error> {
        self.verify_for(Purpose::ServerAuth, leaf, intermediates, now)
    }

    /// Checks that `leaf` chains to a trust anchor for client
    /// authentication at `now`, and returns the path found. A client
    /// certificate is not matched against any name.
    ///
    /// Paths are built and checked as by [`verify_chain`](Self::verify_chain),
    /// except that the end-entity certificate and each intermediate must
    /// list `id-kp-clientAuth`, rather than `id-kp-serverAuth`, if they
    /// have an extended key usage extension. `anyExtendedKeyUsage` does not
    /// count, as for server authentication.
    ///
    /// # Errors
    ///
    /// The errors of [`verify_chain`](Self::verify_chain), with
    /// [`Error::RequiredEkuNotFound`] for a certificate whose extended key
    /// usage lacks `id-kp-clientAuth`.
    ///
    /// ```
    /// use torajs_x509::{Cert, Error, TrustAnchor, UnixTime, Verifier};
    ///
    /// fn check(roots: &[TrustAnchor<'_>], leaf: &[u8], now: UnixTime) -> Result<(), Error> {
    ///     let leaf = Cert::parse(leaf)?;
    ///     Verifier::new(roots).verify_client_cert(&leaf, &[], now)?;
    ///     Ok(())
    /// }
    ///
    /// let now = UnixTime::from_secs(1_700_000_000);
    /// assert_eq!(check(&[], &[0x30, 0x00], now), Err(Error::BadDer));
    /// ```
    pub fn verify_client_cert<'a>(
        &self,
        leaf: &Cert<'a>,
        intermediates: &[&'a [u8]],
        now: UnixTime,
    ) -> Result<VerifiedPath<'a, 't>, Error> {
        self.verify_for(Purpose::ClientAuth, leaf, intermediates, now)
    }

    /// Checks that `leaf` chains to a trust anchor for document signing at
    /// `signing_time`, and returns the path found. No name is matched.
    ///
    /// Paths are built and checked as by [`verify_chain`](Self::verify_chain),
    /// except for extended key usage: the end-entity certificate and each
    /// intermediate, if they have an extended key usage extension, must list
    /// one of `anyExtendedKeyUsage`, `id-kp-emailProtection`,
    /// `id-kp-documentSigning` (RFC 9336), Adobe Authentic Documents Trust
    /// or Microsoft Document Signing (in [`oid`](crate::oid):
    /// `ANY_EXTENDED_KEY_USAGE`, `KP_EMAIL_PROTECTION`,
    /// `KP_DOCUMENT_SIGNING`, `ADOBE_AUTHENTIC_DOCUMENTS_TRUST`,
    /// `MS_KP_DOCUMENT_SIGNING`). A certificate without the extension
    /// is not restricted. `anyExtendedKeyUsage` counts here only: for
    /// [`verify_chain`](Self::verify_chain),
    /// [`verify_server_cert`](Self::verify_server_cert) and
    /// [`verify_client_cert`](Self::verify_client_cert) it does not.
    ///
    /// `signing_time` is the moment every certificate of the path must be
    /// valid at, end entity and intermediates alike (the anchor's validity
    /// is not read). A certificate that has expired since it signed passes
    /// when given the time it signed at. The crate reads no clock: whether
    /// `signing_time` can be trusted, for instance because it comes from a
    /// verified time stamp, is for the caller to decide.
    ///
    /// This function does not check key usage. Whether the end-entity
    /// certificate must allow `digitalSignature` or `nonRepudiation`
    /// depends on the signature format, and is for the caller to check:
    /// read it from [`VerifiedPath::end_entity`] with [`Cert::key_usage`]
    /// and [`KeyUsage`](crate::ext::KeyUsage).
    ///
    /// Name constraints are applied as by [`verify_chain`](Self::verify_chain),
    /// which compares only `dNSName` and `iPAddress` names (see
    /// [`NameConstraints::check`](crate::NameConstraints::check)). A path
    /// through a CA certificate or anchor with `directoryName` constraints
    /// fails with [`Error::NameConstraintViolation`] when a certificate
    /// below it has a non-empty subject, and one with `rfc822Name`
    /// constraints fails when a certificate below it has an `rfc822Name`
    /// subject alternative name, even where the constraint would allow the
    /// name. Certificates signed with SHA-1 or MD5 are refused with
    /// [`Error::UnsupportedSignatureAlgorithm`].
    ///
    /// # Errors
    ///
    /// The errors of [`verify_chain`](Self::verify_chain), with
    /// [`Error::RequiredEkuNotFound`] for a certificate whose extended key
    /// usage lists none of the purposes above.
    ///
    /// ```
    /// use torajs_x509::{Cert, Error, TrustAnchor, UnixTime, Verifier};
    ///
    /// fn check(roots: &[TrustAnchor<'_>], signer: &[u8], signed_at: UnixTime) -> Result<(), Error> {
    ///     let signer = Cert::parse(signer)?;
    ///     Verifier::new(roots).verify_document_signing_cert(&signer, &[], signed_at)?;
    ///     Ok(())
    /// }
    ///
    /// let signed_at = UnixTime::from_secs(1_700_000_000);
    /// assert_eq!(check(&[], &[0x30, 0x00], signed_at), Err(Error::BadDer));
    /// ```
    pub fn verify_document_signing_cert<'a>(
        &self,
        leaf: &Cert<'a>,
        intermediates: &[&'a [u8]],
        signing_time: UnixTime,
    ) -> Result<VerifiedPath<'a, 't>, Error> {
        self.verify_for(Purpose::DocumentSigning, leaf, intermediates, signing_time)
    }

    fn verify_for<'a>(
        &self,
        purpose: Purpose,
        leaf: &Cert<'a>,
        intermediates: &[&'a [u8]],
        now: UnixTime,
    ) -> Result<VerifiedPath<'a, 't>, Error> {
        check_time(leaf, now)?;
        check_eku(leaf, purpose)?;
        search::build(
            self.anchors,
            self.max_depth,
            self.budget,
            purpose,
            leaf,
            intermediates,
            now,
        )
    }
}
