//! Depth-first search for a valid path, over a fixed-size path on the
//! stack.

use super::{MAX_PATH_INTERMEDIATES, VerifiedPath};
use crate::ext::{BasicConstraints, ExtendedKeyUsage, KeyUsage};
use crate::{Budget, Cert, Error, NameConstraints, TrustAnchor, UnixTime, oid, verify_signature};

// the extended key usage purpose a path is validated for
#[derive(Clone, Copy)]
pub(super) enum Purpose {
    ServerAuth,
    ClientAuth,
    DocumentSigning,
    TimeStamping,
}

// any one of these in an extended key usage extension allows document
// signing
const DOCUMENT_SIGNING: &[&[u8]] = &[
    oid::ANY_EXTENDED_KEY_USAGE,
    oid::KP_EMAIL_PROTECTION,
    oid::KP_DOCUMENT_SIGNING,
    oid::ADOBE_AUTHENTIC_DOCUMENTS_TRUST,
    oid::MS_KP_DOCUMENT_SIGNING,
];

impl Purpose {
    fn allows(self, eku: &ExtendedKeyUsage<'_>) -> bool {
        match self {
            Purpose::ServerAuth => eku.contains(oid::KP_SERVER_AUTH),
            Purpose::ClientAuth => eku.contains(oid::KP_CLIENT_AUTH),
            Purpose::DocumentSigning => eku.purposes().any(|p| DOCUMENT_SIGNING.contains(&p)),
            Purpose::TimeStamping => eku.contains(oid::KP_TIME_STAMPING),
        }
    }
}

pub(super) fn build<'a, 'v>(
    anchors: &'v [TrustAnchor<'v>],
    max_depth: usize,
    budget: Budget,
    purpose: Purpose,
    leaf: &Cert<'a>,
    intermediates: &[&'a [u8]],
    now: UnixTime,
) -> Result<VerifiedPath<'a, 'v>, Error> {
    let mut path = Path {
        certs: [None; MAX_PATH_INTERMEDIATES + 1],
        len: 1,
    };
    path.certs[0] = Some(*leaf);
    let mut search = Search {
        anchors,
        max_depth,
        intermediates,
        now,
        budget,
        purpose,
    };
    search.extend(&mut path)
}

// the leaf at index 0, then each issuer found so far
struct Path<'a> {
    certs: [Option<Cert<'a>>; MAX_PATH_INTERMEDIATES + 1],
    len: usize,
}

impl<'a> Path<'a> {
    fn get(&self, i: usize) -> Cert<'a> {
        self.certs[i].expect("slots below len are filled")
    }

    fn top(&self) -> Cert<'a> {
        self.get(self.len - 1)
    }

    // intermediates in the path that count towards depth and path length
    fn counted_intermediates(&self) -> usize {
        (1..self.len)
            .filter(|&i| !is_self_issued(&self.get(i)))
            .count()
    }
}

struct Search<'v, 'i, 'a> {
    anchors: &'v [TrustAnchor<'v>],
    max_depth: usize,
    intermediates: &'i [&'a [u8]],
    now: UnixTime,
    budget: Budget,
    purpose: Purpose,
}

impl<'v, 'a> Search<'v, '_, 'a> {
    fn extend(&mut self, path: &mut Path<'a>) -> Result<VerifiedPath<'a, 'v>, Error> {
        self.budget.spend_build_chain_call()?;
        let child = path.top();
        let mut error = Error::UnknownIssuer;
        for anchor in self.anchors {
            if anchor.subject() != child.issuer() {
                continue;
            }
            match self.try_anchor(anchor, path) {
                Ok(()) => return Ok(VerifiedPath::new(path.get(0), path.certs, path.len, anchor)),
                Err(e) => error = keep(error, e)?,
            }
        }
        for &der in self.intermediates {
            // an unreadable candidate is a refused one, whatever its subject
            let issuer = match Cert::parse(der) {
                Ok(issuer) => issuer,
                Err(e) => {
                    error = keep(error, e)?;
                    continue;
                }
            };
            if issuer.subject() != child.issuer() || in_path(path, &issuer) {
                continue;
            }
            match self.try_intermediate(issuer, path) {
                Ok(found) => return Ok(found),
                Err(e) => error = keep(error, e)?,
            }
        }
        Err(error)
    }

    fn try_anchor(&mut self, anchor: &TrustAnchor<'_>, path: &Path<'a>) -> Result<(), Error> {
        self.check_signed(&path.top(), anchor.spki())?;
        self.check_name_constraints(anchor.name_constraints(), path)
    }

    fn try_intermediate(
        &mut self,
        issuer: Cert<'a>,
        path: &mut Path<'a>,
    ) -> Result<VerifiedPath<'a, 'v>, Error> {
        let self_issued = is_self_issued(&issuer);
        let below = path.counted_intermediates();
        if path.len > MAX_PATH_INTERMEDIATES || below + usize::from(!self_issued) > self.max_depth {
            return Err(Error::MaximumPathDepthExceeded);
        }
        check_time(&issuer, self.now)?;
        let bc = match issuer.basic_constraints() {
            Some(bc) => BasicConstraints::from_der(bc)?,
            None => return Err(Error::EndEntityUsedAsCa),
        };
        if !bc.is_ca() {
            return Err(Error::EndEntityUsedAsCa);
        }
        if let Some(limit) = bc.path_len_constraint()
            && (below as u64) > limit
        {
            return Err(Error::PathLenConstraintViolated);
        }
        if let Some(ku) = issuer.key_usage()
            && !KeyUsage::from_der(ku)?.key_cert_sign()
        {
            return Err(Error::IssuerNotCertSigner);
        }
        check_eku(&issuer, self.purpose)?;
        self.check_signed(&path.top(), issuer.spki())?;
        self.check_name_constraints(issuer.name_constraints(), path)?;
        path.certs[path.len] = Some(issuer);
        path.len += 1;
        let result = self.extend(path);
        path.len -= 1;
        path.certs[path.len] = None;
        result
    }

    fn check_signed(&mut self, cert: &Cert<'_>, spki: &[u8]) -> Result<(), Error> {
        self.budget.spend_signature()?;
        verify_signature(
            cert.signature_algorithm(),
            spki,
            cert.tbs(),
            cert.signature(),
        )
    }

    // the constraints of the certificate about to top the path apply to
    // every certificate already in it but self-issued intermediates
    fn check_name_constraints(
        &mut self,
        constraints: Option<&[u8]>,
        path: &Path<'a>,
    ) -> Result<(), Error> {
        let Some(der) = constraints else {
            return Ok(());
        };
        let constraints = NameConstraints::from_der(der)?;
        for i in 0..path.len {
            let cert = path.get(i);
            if i == 0 || !is_self_issued(&cert) {
                constraints.check(&cert, &mut self.budget)?;
            }
        }
        Ok(())
    }
}

// a budget error ends the search; otherwise the first error that says more
// than `UnknownIssuer` is the one reported, in depth-first order
fn keep(current: Error, new: Error) -> Result<Error, Error> {
    match new {
        Error::MaximumSignatureChecksExceeded
        | Error::MaximumPathBuildCallsExceeded
        | Error::MaximumNameConstraintComparisonsExceeded => Err(new),
        _ if current == Error::UnknownIssuer => Ok(new),
        _ => Ok(current),
    }
}

pub(super) fn check_time(cert: &Cert<'_>, now: UnixTime) -> Result<(), Error> {
    if now < cert.not_before() {
        Err(Error::CertNotValidYet)
    } else if now > cert.not_after() {
        Err(Error::CertExpired)
    } else {
        Ok(())
    }
}

// anyExtendedKeyUsage stands in for document signing only; for server and
// client authentication it does not, as in rustls/webpki and BoringSSL
pub(super) fn check_eku(cert: &Cert<'_>, purpose: Purpose) -> Result<(), Error> {
    match cert.extended_key_usage() {
        Some(eku) if !purpose.allows(&ExtendedKeyUsage::from_der(eku)?) => {
            Err(Error::RequiredEkuNotFound)
        }
        _ => Ok(()),
    }
}

// the end entity of a time-stamping path must carry a critical extended key
// usage extension listing id-kp-timeStamping alone (RFC 3161 §2.3); other
// end entities are held to the rule for intermediates
pub(super) fn check_leaf_eku(cert: &Cert<'_>, purpose: Purpose) -> Result<(), Error> {
    let Purpose::TimeStamping = purpose else {
        return check_eku(cert, purpose);
    };
    let Some(der) = cert.extended_key_usage() else {
        return Err(Error::RequiredEkuNotFound);
    };
    let eku = ExtendedKeyUsage::from_der(der)?;
    if !purpose.allows(&eku) {
        Err(Error::RequiredEkuNotFound)
    } else if eku.purposes().count() != 1 {
        Err(Error::UnexpectedEkuPurpose)
    } else if !cert.extended_key_usage_critical() {
        Err(Error::EkuNotCritical)
    } else {
        Ok(())
    }
}

fn is_self_issued(cert: &Cert<'_>) -> bool {
    cert.subject() == cert.issuer()
}

// a certificate with the subject and key of one already in the path would
// only lead around a loop
fn in_path(path: &Path<'_>, cert: &Cert<'_>) -> bool {
    (0..path.len).any(|i| {
        let c = path.get(i);
        c.subject() == cert.subject() && c.spki() == cert.spki()
    })
}
