//! How macOS trust settings decide whether a certificate is a trusted
//! root, kept apart from the framework calls so that it can be tested on
//! any platform.
//!
//! Each of the user, admin and system trust domains holds a set of
//! certificates, each with an array of usage constraints
//! (`SecTrustSettings.h`). The decision follows rustls-native-certs:
//!
//! - no trust settings, or an empty array, means trusted as a root;
//! - otherwise the first constraint that applies to TLS server
//!   authentication and has a decisive `kSecTrustSettingsResult` decides:
//!   `TrustRoot` and `TrustAsRoot` trust, `Deny` refuses; a missing result
//!   counts as `TrustRoot`, and `Unspecified`, `Invalid` and unknown
//!   values are passed over;
//! - the domains are visited user, admin, system, and the first domain
//!   that decides a certificate wins.
//!
//! Where no constraint decides, rustls-native-certs trusts the
//! certificate; here the domain leaves it undecided and a later domain
//! may decide it, and a certificate no domain decides is not trusted.
//! Settings the caller could not read refuse the certificate, so that a
//! `Deny` that was never read cannot be overridden by a later domain.
//!
//! ```
//! use torajs_trust_roots::trust_settings::{Constraint, Merge, RESULT_DENY, Settings};
//!
//! let deny = [Constraint::tls_server(Some(RESULT_DENY))];
//! let mut merge = Merge::new();
//! merge.offer(b"root", Settings::Constraints(&deny).decide()); // user domain
//! merge.offer(b"root", Settings::Absent.decide()); // system domain
//! assert!(merge.into_trusted().is_empty());
//! ```

use crate::DerSet;

/// `kSecTrustSettingsResultTrustRoot`.
pub const RESULT_TRUST_ROOT: i64 = 1;
/// `kSecTrustSettingsResultTrustAsRoot`.
pub const RESULT_TRUST_AS_ROOT: i64 = 2;
/// `kSecTrustSettingsResultDeny`.
pub const RESULT_DENY: i64 = 3;

/// One usage constraint of a trust settings array, as far as the
/// decision reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Constraint {
    applies_to_tls: bool,
    result: Option<i64>,
}

impl Constraint {
    /// A constraint that applies to TLS server authentication (it names
    /// no policy, or the SSL policy), with its raw
    /// `kSecTrustSettingsResult` value, `None` when absent.
    #[must_use]
    pub const fn tls_server(result: Option<i64>) -> Self {
        Constraint {
            applies_to_tls: true,
            result,
        }
    }

    /// A constraint for some other policy, which the decision passes
    /// over, with its raw `kSecTrustSettingsResult` value.
    #[must_use]
    pub const fn other_policy(result: Option<i64>) -> Self {
        Constraint {
            applies_to_tls: false,
            result,
        }
    }
}

/// The trust settings of a certificate in one domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Settings<'a> {
    /// The certificate has no trust settings in the domain
    /// (`errSecItemNotFound`).
    Absent,
    /// The usage constraints, in order.
    Constraints(&'a [Constraint]),
    /// The array exists but its constraints could not be read.
    Unread,
}

/// What one domain's settings say about a certificate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Decision {
    /// Trusted as a root.
    Trust,
    /// Refused; no later domain may trust it.
    Deny,
    /// No constraint decides; a later domain may.
    Undecided,
}

impl Settings<'_> {
    /// What these settings, in one domain, say about the certificate.
    #[must_use]
    pub fn decide(self) -> Decision {
        let constraints = match self {
            Settings::Absent => return Decision::Trust,
            Settings::Unread => return Decision::Deny,
            Settings::Constraints(c) => c,
        };
        if constraints.is_empty() {
            return Decision::Trust;
        }
        for c in constraints.iter().filter(|c| c.applies_to_tls) {
            match c.result.unwrap_or(RESULT_TRUST_ROOT) {
                RESULT_TRUST_ROOT | RESULT_TRUST_AS_ROOT => return Decision::Trust,
                RESULT_DENY => return Decision::Deny,
                _ => {}
            }
        }
        Decision::Undecided
    }
}

/// The decisions of the domains, offered in order user, admin, system;
/// the first decisive one for a certificate stands.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Merge {
    trusted: DerSet,
    denied: DerSet,
}

impl Merge {
    /// No decisions yet.
    #[must_use]
    pub const fn new() -> Self {
        Merge {
            trusted: DerSet::new(),
            denied: DerSet::new(),
        }
    }

    /// Whether an earlier domain already decided the certificate, so that
    /// its settings in this domain need not be read.
    #[must_use]
    pub fn is_decided(&self, der: &[u8]) -> bool {
        self.trusted.contains(der) || self.denied.contains(der)
    }

    /// Records a domain's decision on the certificate `der`, unless an
    /// earlier domain decided it.
    pub fn offer(&mut self, der: &[u8], decision: Decision) {
        if self.is_decided(der) {
            return;
        }
        match decision {
            Decision::Trust => self.trusted.insert(der),
            Decision::Deny => self.denied.insert(der),
            Decision::Undecided => false,
        };
    }

    /// The trusted certificates, in the order first decided.
    #[must_use]
    pub fn into_trusted(self) -> DerSet {
        self.trusted
    }
}

#[cfg(test)]
mod tests {
    use super::{Constraint, Decision, Merge, Settings};
    use std::vec::Vec;

    fn of(constraints: &[(bool, Option<i64>)]) -> Decision {
        let c: Vec<Constraint> = constraints
            .iter()
            .map(|&(tls, r)| {
                if tls {
                    Constraint::tls_server(r)
                } else {
                    Constraint::other_policy(r)
                }
            })
            .collect();
        Settings::Constraints(&c).decide()
    }

    #[test]
    fn one_domain() {
        assert_eq!(Settings::Absent.decide(), Decision::Trust);
        assert_eq!(Settings::Unread.decide(), Decision::Deny);
        assert_eq!(of(&[]), Decision::Trust);
        assert_eq!(of(&[(true, None)]), Decision::Trust);
        assert_eq!(of(&[(true, Some(1))]), Decision::Trust);
        assert_eq!(of(&[(true, Some(2))]), Decision::Trust);
        assert_eq!(of(&[(true, Some(3))]), Decision::Deny);
        // Unspecified, Invalid and unknown values are passed over
        for r in [4, 0, 7, -1] {
            assert_eq!(of(&[(true, Some(r))]), Decision::Undecided);
            assert_eq!(of(&[(true, Some(r)), (true, Some(3))]), Decision::Deny);
        }
        // constraints for other policies are passed over
        assert_eq!(of(&[(false, Some(3))]), Decision::Undecided);
        assert_eq!(of(&[(false, Some(3)), (true, Some(1))]), Decision::Trust);
        assert_eq!(of(&[(false, Some(1)), (true, Some(3))]), Decision::Deny);
        // the first decisive constraint wins
        assert_eq!(of(&[(true, Some(1)), (true, Some(3))]), Decision::Trust);
    }

    #[test]
    fn domains_in_order() {
        let mut m = Merge::new();
        // user: a denied, b undecided, c unread
        m.offer(b"a", Decision::Deny);
        m.offer(b"b", Decision::Undecided);
        m.offer(b"c", Settings::Unread.decide());
        // admin: d trusted
        m.offer(b"d", Decision::Trust);
        // system: all four absent from settings, plus e
        for der in [&b"a"[..], b"b", b"c", b"d", b"e"] {
            m.offer(der, Settings::Absent.decide());
        }
        assert!(m.is_decided(b"a") && !m.is_decided(b"f"));
        let trusted = m.into_trusted();
        assert_eq!(trusted.iter().collect::<Vec<_>>(), [&b"d"[..], b"b", b"e"]);
    }
}
