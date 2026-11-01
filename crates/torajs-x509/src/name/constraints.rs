//! The name constraints extension (RFC 5280 §4.2.1.10).

use super::{GeneralName, dns, general_names, ip, read_general_name};
use crate::der::{Reader, Tag};
use crate::{Budget, Cert, Error};

/// A decoded name constraints extension, which a CA certificate uses to
/// limit the names of every certificate below it.
///
/// ```
/// use torajs_x509::{Error, NameConstraints};
///
/// // NameConstraints ::= SEQUENCE { permittedSubtrees [0] {
/// //   GeneralSubtree ::= SEQUENCE { dNSName "example.com" } } }
/// let mut der = vec![0x30, 0x11, 0xa0, 0x0f, 0x30, 0x0d, 0x82, 0x0b];
/// der.extend_from_slice(b"example.com");
/// assert!(NameConstraints::from_der(&der).is_ok());
///
/// // neither permittedSubtrees nor excludedSubtrees
/// assert_eq!(NameConstraints::from_der(&[0x30, 0x00]), Err(Error::MalformedNameConstraint));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NameConstraints<'a> {
    permitted: Option<&'a [u8]>,
    excluded: Option<&'a [u8]>,
}

impl<'a> NameConstraints<'a> {
    /// Decodes `NameConstraints ::= SEQUENCE { permittedSubtrees [0]
    /// GeneralSubtrees OPTIONAL, excludedSubtrees [1] GeneralSubtrees
    /// OPTIONAL }`, as [`Cert::name_constraints`] holds it, and checks
    /// every subtree.
    ///
    /// - At least one of the two lists must be present, and a present
    ///   list must not be empty.
    /// - `minimum` and `maximum` must be absent: RFC 5280 forbids them to
    ///   CAs and the crate does not apply them.
    /// - A `dNSName` base is a DNS name, a DNS name with a leading dot
    ///   (`.example.com`, which covers only the names below it), or empty
    ///   (which covers every name); it may not contain `*` or end with a
    ///   dot.
    /// - An `iPAddress` base is an address and a mask, 8 or 32 bytes in
    ///   all; the mask must be a CIDR prefix (one bits, then zero bits).
    /// - Bases of other types are accepted here; [`check`](Self::check)
    ///   refuses every name of their type. A base whose identifier is not
    ///   one of the nine `GeneralName` forms of RFC 5280 §4.2.1.6 is
    ///   malformed DER.
    ///
    /// # Errors
    ///
    /// [`Error::MalformedNameConstraint`] when a rule above is broken;
    /// [`Error::BadDer`] or [`Error::TrailingData`] for malformed DER.
    pub fn from_der(der: &'a [u8]) -> Result<Self, Error> {
        let (permitted, excluded) = Reader::read_all(der, |r| {
            r.read_sequence(|r| {
                let permitted = r.read_optional(Tag::context_constructed(0))?;
                let excluded = r.read_optional(Tag::context_constructed(1))?;
                Ok((permitted, excluded))
            })
        })?;
        if permitted.is_none() && excluded.is_none() {
            return Err(Error::MalformedNameConstraint);
        }
        for subtrees in [permitted, excluded].into_iter().flatten() {
            if subtrees.is_empty() {
                return Err(Error::MalformedNameConstraint);
            }
            for base in Bases(Reader::new(subtrees)) {
                let valid = match base? {
                    GeneralName::Dns(base) => dns::is_valid(base, dns::Role::Constraint),
                    GeneralName::Ip(base) => ip::is_valid_constraint(base),
                    GeneralName::Directory | GeneralName::Other(_) => true,
                };
                if !valid {
                    return Err(Error::MalformedNameConstraint);
                }
            }
        }
        Ok(NameConstraints {
            permitted,
            excluded,
        })
    }

    /// Checks every name of `cert` against the constraints: the subject
    /// distinguished name, unless it is empty, and each entry of the
    /// subject alternative name extension. An `emailAddress` attribute of
    /// the subject is not checked against `rfc822Name` bases.
    ///
    /// A name is checked only against bases of its own type. It must lie
    /// in at least one permitted subtree of its type, if there are any,
    /// and in no excluded subtree.
    ///
    /// - `dNSName`: by whole labels, ignoring ASCII case. A wildcard entry
    ///   stands for every name it could match: it is permitted only when
    ///   all of them are, and excluded when any of them is.
    /// - `iPAddress`: the address under the mask; an address of the other
    ///   family is outside the range.
    /// - `directoryName`, which includes the subject: the crate does not
    ///   compare distinguished names, so any `directoryName` base makes
    ///   every such name fail, whether the base is permitted or excluded.
    /// - Any other type: a name of the same type as a base fails.
    ///
    /// The `critical` flag of the extension is not consulted: a
    /// constraint the crate cannot apply fails closed either way. Each
    /// comparison of a name with a base takes one from the name constraint
    /// comparisons of `budget`, which a path verifier shares across a
    /// whole path to bound its work; the other limits are not touched.
    ///
    /// # Errors
    ///
    /// - [`Error::NameConstraintViolation`] when a name breaks a
    ///   constraint, or is of a type the crate cannot compare.
    /// - [`Error::MalformedDnsIdentifier`] for a `dNSName` entry that is
    ///   not a valid DNS name, when there are `dNSName` constraints.
    /// - [`Error::MaximumNameConstraintComparisonsExceeded`] when the
    ///   comparisons of `budget` run out.
    /// - [`Error::BadDer`] for a malformed subject alternative name.
    pub fn check(&self, cert: &Cert<'_>, budget: &mut Budget) -> Result<(), Error> {
        // an empty Name is two bytes: SEQUENCE, length 0
        if cert.subject().len() > 2 {
            self.check_name(GeneralName::Directory, budget)?;
        }
        if let Some(san) = cert.subject_alt_name() {
            for name in general_names(san)? {
                self.check_name(name?, budget)?;
            }
        }
        Ok(())
    }

    fn check_name(&self, name: GeneralName<'_>, budget: &mut Budget) -> Result<(), Error> {
        if let Some(permitted) = self.permitted {
            let mut same_type = false;
            let mut inside = false;
            for base in Bases(Reader::new(permitted)) {
                if let Some(hit) = compare(name, base?, false, budget)? {
                    same_type = true;
                    if hit {
                        inside = true;
                        break;
                    }
                }
            }
            if same_type && !inside {
                return Err(Error::NameConstraintViolation);
            }
        }
        if let Some(excluded) = self.excluded {
            for base in Bases(Reader::new(excluded)) {
                if compare(name, base?, true, budget)? == Some(true) {
                    return Err(Error::NameConstraintViolation);
                }
            }
        }
        Ok(())
    }
}

// `None` when the base is of another type than the name; otherwise
// whether the name lies in the base's subtree
fn compare(
    name: GeneralName<'_>,
    base: GeneralName<'_>,
    excluded: bool,
    budget: &mut Budget,
) -> Result<Option<bool>, Error> {
    budget.spend_name_constraint_comparison()?;
    Ok(match (name, base) {
        (GeneralName::Dns(name), GeneralName::Dns(base)) => {
            if !dns::is_valid(name, dns::Role::Presented) {
                return Err(Error::MalformedDnsIdentifier);
            }
            Some(dns::matches_constraint(name, base, excluded))
        }
        (GeneralName::Ip(name), GeneralName::Ip(base)) => Some(ip::matches_constraint(name, base)),
        // never inside a permitted subtree, always inside an excluded one
        (GeneralName::Directory, GeneralName::Directory) => Some(excluded),
        (GeneralName::Other(a), GeneralName::Other(b)) if a == b => {
            return Err(Error::NameConstraintViolation);
        }
        _ => None,
    })
}

// GeneralSubtrees ::= SEQUENCE OF GeneralSubtree, read one base at a time;
// GeneralSubtree ::= SEQUENCE { base, minimum [0] DEFAULT 0, maximum [1] }
struct Bases<'a>(Reader<'a>);

impl<'a> Iterator for Bases<'a> {
    type Item = Result<GeneralName<'a>, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.0.is_empty() {
            return None;
        }
        let base = self.0.read_sequence(|r| {
            let base = read_general_name(r)?;
            if r.is_empty() {
                Ok(base)
            } else {
                Err(Error::MalformedNameConstraint)
            }
        });
        if base.is_err() {
            self.0 = Reader::new(&[]);
        }
        Some(base)
    }
}
