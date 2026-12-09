//! Path validation for signing purposes: document signing and time
//! stamping.

use super::search::Purpose;
use super::{VerifiedPath, Verifier};
use crate::{Cert, Error, UnixTime};

impl<'t> Verifier<'t> {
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

    /// Checks that `leaf` chains to a trust anchor for time stamping at
    /// `at`, and returns the path found. No name is matched.
    ///
    /// The end-entity certificate, the certificate of a time-stamping
    /// authority, must have an extended key usage extension that is marked
    /// critical and lists `id-kp-timeStamping` and no other key purpose
    /// (RFC 3161 §2.3); `anyExtendedKeyUsage` does not count. Each
    /// intermediate is held to the rule of the other entry points: if it has
    /// an extended key usage extension, it must list `id-kp-timeStamping`,
    /// critical or not, and `anyExtendedKeyUsage` does not count. Everything
    /// else is checked as by [`verify_chain`](Self::verify_chain).
    ///
    /// `at` is the moment every certificate of the path must be valid at,
    /// usually the `genTime` of the time-stamp token; the anchor's validity
    /// is not read, and the crate reads no clock. Key usage is not checked:
    /// read it from [`VerifiedPath::end_entity`] with [`Cert::key_usage`]
    /// and [`KeyUsage`](crate::ext::KeyUsage). Name constraints and
    /// signature algorithms are handled as by
    /// [`verify_document_signing_cert`](Self::verify_document_signing_cert).
    ///
    /// # Errors
    ///
    /// The errors of [`verify_chain`](Self::verify_chain), and for the
    /// end-entity certificate:
    ///
    /// - [`Error::RequiredEkuNotFound`] when it has no extended key usage
    ///   extension, or one without `id-kp-timeStamping`.
    /// - [`Error::UnexpectedEkuPurpose`] when the extension lists
    ///   `id-kp-timeStamping` and any other key purpose.
    /// - [`Error::EkuNotCritical`] when the extension lists
    ///   `id-kp-timeStamping` alone but is not marked critical.
    ///
    /// [`Error::EkuNotCritical`] is returned only after every other check
    /// has passed: a path was built and its signatures verified, every
    /// certificate of it is valid at `at`, the name constraints and the
    /// budget were met, and the end-entity certificate lists
    /// `id-kp-timeStamping` and no other key purpose. So a certificate that
    /// fails with it would verify if its extended key usage extension were
    /// marked critical and nothing else changed; a path that is wrong in
    /// any other way fails with that other error.
    ///
    /// ```
    /// use torajs_x509::{Cert, Error, TrustAnchor, UnixTime, Verifier};
    ///
    /// fn check(roots: &[TrustAnchor<'_>], tsa: &[u8], gen_time: UnixTime) -> Result<(), Error> {
    ///     let tsa = Cert::parse(tsa)?;
    ///     Verifier::new(roots).verify_time_stamping_cert(&tsa, &[], gen_time)?;
    ///     Ok(())
    /// }
    ///
    /// let gen_time = UnixTime::from_secs(1_700_000_000);
    /// assert_eq!(check(&[], &[0x30, 0x00], gen_time), Err(Error::BadDer));
    /// ```
    pub fn verify_time_stamping_cert<'a>(
        &self,
        leaf: &Cert<'a>,
        intermediates: &[&'a [u8]],
        at: UnixTime,
    ) -> Result<VerifiedPath<'a, 't>, Error> {
        let path = self.verify_for(Purpose::TimeStamping, leaf, intermediates, at)?;
        if !leaf.extended_key_usage_critical() {
            return Err(Error::EkuNotCritical);
        }
        Ok(path)
    }
}
