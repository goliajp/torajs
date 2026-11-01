//! Trust anchors (RFC 5280 §6.1.1 (d)).

use crate::ext::{BasicConstraints, KeyUsage};
use crate::{Cert, Error, UnixTime};

/// A trusted public key and the name it certifies under, where every
/// certification path ends.
///
/// Only the subject name, the public key and the name constraints of an
/// anchor take part in path validation, as in rustls/webpki: an anchor's
/// validity period, basic constraints, key usage and extended key usage
/// are not checked, since trusting it is the caller's decision (RFC 5280
/// §6.1.1 takes the anchor as an input to the algorithm). The end of the
/// validity period is kept so that whoever loads a set of trusted roots
/// can leave out the expired ones; path validation does not read it.
/// [`from_root_cert_der`](Self::from_root_cert_der) is the stricter
/// constructor for loading a root store: it refuses the roots BoringSSL
/// refuses as anchors.
///
/// ```
/// use torajs_x509::{Error, TrustAnchor};
///
/// assert_eq!(TrustAnchor::from_cert_der(&[0x30, 0x00]), Err(Error::BadDer));
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TrustAnchor<'a> {
    subject: &'a [u8],
    spki: &'a [u8],
    name_constraints: Option<&'a [u8]>,
    not_after: Option<UnixTime>,
}

impl<'a> TrustAnchor<'a> {
    /// An anchor from its parts, for a trusted key that does not come as a
    /// certificate. Nothing is parsed here: a malformed public key or
    /// malformed name constraints fail every path that ends at the anchor.
    /// [`not_after`](Self::not_after) is `None`.
    #[must_use]
    pub const fn new(
        subject: &'a [u8],
        spki: &'a [u8],
        name_constraints: Option<&'a [u8]>,
    ) -> Self {
        TrustAnchor {
            subject,
            spki,
            name_constraints,
            not_after: None,
        }
    }

    /// Takes the subject, public key, name constraints and `notAfter` of a
    /// DER X.509 v3 certificate, usually a self-signed root.
    ///
    /// The certificate is parsed as [`Cert::parse`] does, except that a
    /// critical extension the crate does not process is ignored rather
    /// than refused. Neither its signature nor its name constraints are
    /// checked here; malformed name constraints fail every path that ends
    /// at the anchor.
    ///
    /// # Errors
    ///
    /// The errors of [`Cert::parse`] other than
    /// [`Error::UnsupportedCriticalExtension`].
    pub fn from_cert_der(der: &'a [u8]) -> Result<Self, Error> {
        let cert = Cert::parse_with(der, true)?;
        Ok(TrustAnchor {
            subject: cert.subject(),
            spki: cert.spki(),
            name_constraints: cert.name_constraints(),
            not_after: Some(cert.not_after()),
        })
    }

    /// Takes a certificate from a store of trusted roots, refusing the
    /// roots that cannot stand as a CA at `now`, as BoringSSL refuses
    /// them as trust anchors:
    ///
    /// - the certificate fails [`Cert::parse`], which also refuses an
    ///   unknown critical extension and a critical authority or subject
    ///   key identifier;
    /// - `now` is after its `notAfter`;
    /// - it has no basic constraints extension, or `cA` is not set;
    /// - it has a key usage extension without `keyCertSign`.
    ///
    /// `notBefore` is not compared with `now`: a store is loaded once and
    /// used for a long time, and path validation, which reads the anchor
    /// only for its name, key and constraints, would not catch a root
    /// that becomes valid later either way.
    ///
    /// # Errors
    ///
    /// - The errors of [`Cert::parse`], among them
    ///   [`Error::UnsupportedCriticalExtension`],
    ///   [`Error::CriticalAuthorityKeyIdentifier`] and
    ///   [`Error::CriticalSubjectKeyIdentifier`].
    /// - [`Error::CertExpired`] when `now` is after `notAfter`.
    /// - [`Error::RootMissingBasicConstraints`] or [`Error::RootNotCa`].
    /// - [`Error::IssuerNotCertSigner`] for a key usage without
    ///   `keyCertSign`.
    /// - [`Error::BadDer`] or [`Error::TrailingData`] for malformed basic
    ///   constraints or key usage.
    pub fn from_root_cert_der(der: &'a [u8], now: UnixTime) -> Result<Self, Error> {
        let cert = Cert::parse(der)?;
        if now > cert.not_after() {
            return Err(Error::CertExpired);
        }
        let bc = cert
            .basic_constraints()
            .ok_or(Error::RootMissingBasicConstraints)?;
        if !BasicConstraints::from_der(bc)?.is_ca() {
            return Err(Error::RootNotCa);
        }
        if let Some(ku) = cert.key_usage()
            && !KeyUsage::from_der(ku)?.key_cert_sign()
        {
            return Err(Error::IssuerNotCertSigner);
        }
        Ok(TrustAnchor {
            subject: cert.subject(),
            spki: cert.spki(),
            name_constraints: cert.name_constraints(),
            not_after: Some(cert.not_after()),
        })
    }

    /// The whole DER encoding of the subject `Name`, compared byte for
    /// byte with the issuer of the certificate the anchor signs.
    #[must_use]
    pub const fn subject(&self) -> &'a [u8] {
        self.subject
    }

    /// The whole DER encoding of the `SubjectPublicKeyInfo`.
    #[must_use]
    pub const fn spki(&self) -> &'a [u8] {
        self.spki
    }

    /// The name constraints extension value, applied to every certificate
    /// of a path that ends at this anchor, if any.
    #[must_use]
    pub const fn name_constraints(&self) -> Option<&'a [u8]> {
        self.name_constraints
    }

    /// The `notAfter` of the certificate the anchor was taken from, or
    /// `None` for an anchor made with [`new`](Self::new). Path validation
    /// does not read it; it is there so that whoever loads a set of
    /// trusted roots can leave out the expired ones.
    #[must_use]
    pub const fn not_after(&self) -> Option<UnixTime> {
        self.not_after
    }
}
