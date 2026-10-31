//! Trust anchors (RFC 5280 §6.1.1 (d)).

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
