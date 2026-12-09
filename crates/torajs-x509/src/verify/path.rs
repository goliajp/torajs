//! The path a successful validation found.

use super::MAX_PATH_INTERMEDIATES;
use crate::{Cert, TrustAnchor};

/// A certification path that passed validation: the end-entity
/// certificate, the intermediates above it, and the trust anchor that
/// signed the topmost certificate.
///
/// Returned by [`Verifier::verify_chain`](crate::Verifier::verify_chain),
/// [`Verifier::verify_server_cert`](crate::Verifier::verify_server_cert),
/// [`Verifier::verify_client_cert`](crate::Verifier::verify_client_cert),
/// [`Verifier::verify_document_signing_cert`](crate::Verifier::verify_document_signing_cert) and
/// [`Verifier::verify_time_stamping_cert`](crate::Verifier::verify_time_stamping_cert),
/// so that a caller that reports the chain (the issuer chain of a TLS
/// peer, for one) does not build it again.
///
/// ```
/// use torajs_x509::{Cert, Error, TrustAnchor, UnixTime, Verifier};
///
/// // the subjects along the path, end entity first, anchor last
/// fn subjects<'a>(
///     roots: &'a [TrustAnchor<'a>],
///     leaf: &Cert<'a>,
///     intermediates: &[&'a [u8]],
///     now: UnixTime,
/// ) -> Result<Vec<&'a [u8]>, Error> {
///     let path = Verifier::new(roots).verify_chain(leaf, intermediates, now)?;
///     let mut out = vec![path.end_entity().subject()];
///     out.extend(path.intermediates().map(|c| c.subject()));
///     out.push(path.anchor().subject());
///     Ok(out)
/// }
/// # let _ = subjects;
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct VerifiedPath<'a, 't> {
    end_entity: Cert<'a>,
    // the end entity at index 0, then each issuer; slots below `len` are filled
    certs: [Option<Cert<'a>>; MAX_PATH_INTERMEDIATES + 1],
    len: usize,
    anchor: &'t TrustAnchor<'t>,
}

impl<'a, 't> VerifiedPath<'a, 't> {
    pub(super) const fn new(
        end_entity: Cert<'a>,
        certs: [Option<Cert<'a>>; MAX_PATH_INTERMEDIATES + 1],
        len: usize,
        anchor: &'t TrustAnchor<'t>,
    ) -> Self {
        VerifiedPath {
            end_entity,
            certs,
            len,
            anchor,
        }
    }

    /// The end-entity certificate the path starts at.
    #[must_use]
    pub const fn end_entity(&self) -> Cert<'a> {
        self.end_entity
    }

    /// The intermediate certificates, from the issuer of the end entity
    /// up to the certificate the anchor signed; none when the anchor
    /// signed the end entity itself.
    #[must_use]
    pub fn intermediates(&self) -> Intermediates<'_, 'a> {
        Intermediates(self.certs[1..self.len].iter())
    }

    /// The trust anchor that signed the topmost certificate.
    #[must_use]
    pub const fn anchor(&self) -> &'t TrustAnchor<'t> {
        self.anchor
    }
}

/// Iterator over the intermediates of a [`VerifiedPath`], from the issuer
/// of the end entity upwards.
#[derive(Clone, Debug)]
pub struct Intermediates<'p, 'a>(core::slice::Iter<'p, Option<Cert<'a>>>);

impl<'a> Iterator for Intermediates<'_, 'a> {
    type Item = Cert<'a>;

    fn next(&mut self) -> Option<Cert<'a>> {
        self.0.next().and_then(|c| *c)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl<'a> DoubleEndedIterator for Intermediates<'_, 'a> {
    fn next_back(&mut self) -> Option<Cert<'a>> {
        self.0.next_back().and_then(|c| *c)
    }
}

impl ExactSizeIterator for Intermediates<'_, '_> {}

impl core::iter::FusedIterator for Intermediates<'_, '_> {}
