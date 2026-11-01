//! DNS names: syntax, host-name matching (RFC 9525 §6.3) and the
//! subtree rule of DNS name constraints (RFC 5280 §4.2.1.10).

use core::fmt;
use core::hash::{Hash, Hasher};

use crate::Error;

/// A syntactically valid DNS host name, as a client names the server.
///
/// Accepted: ASCII letters, digits, `-` and `_`; labels of 1 to 63
/// characters that neither start nor end with `-`; at most 253 characters
/// in all, not counting one optional trailing dot (an absolute name); a
/// last label that is not all digits, so that an IPv4 literal is never
/// read as a DNS name. Refused: empty labels, `*` anywhere, and any
/// non-ASCII character (an internationalized name must be given as its
/// A-label form, `xn--…`).
///
/// `_` is outside the letter-digit-hyphen rule of RFC 1123 but appears in
/// certificates in use, and Go, BoringSSL and rustls/webpki accept it.
///
/// Equality and hashing ignore ASCII case and the trailing dot.
///
/// ```
/// use torajs_x509::{DnsName, Error};
///
/// let name = DnsName::try_from("Example.COM.")?;
/// assert_eq!(name, DnsName::try_from("example.com")?);
/// assert_eq!(name.as_str(), "Example.COM.");
/// assert_eq!(DnsName::try_from("*.example.com"), Err(Error::InvalidDnsName));
/// assert_eq!(DnsName::try_from("a..b"), Err(Error::InvalidDnsName));
/// assert_eq!(DnsName::try_from("bücher.de"), Err(Error::InvalidDnsName));
/// assert_eq!(DnsName::try_from("192.0.2.1"), Err(Error::InvalidDnsName));
/// # Ok::<(), torajs_x509::Error>(())
/// ```
#[derive(Clone, Copy, Debug)]
pub struct DnsName<'a>(&'a str);

impl<'a> DnsName<'a> {
    /// The name exactly as given, including any trailing dot.
    #[must_use]
    pub const fn as_str(&self) -> &'a str {
        self.0
    }

    fn key(&self) -> &'a [u8] {
        strip_root(self.0.as_bytes())
    }
}

impl<'a> TryFrom<&'a str> for DnsName<'a> {
    type Error = Error;

    /// Checks the syntax described on [`DnsName`].
    ///
    /// # Errors
    ///
    /// [`Error::InvalidDnsName`] when `s` breaks any of those rules.
    fn try_from(s: &'a str) -> Result<Self, Error> {
        if is_valid(s.as_bytes(), Role::Reference) {
            Ok(DnsName(s))
        } else {
            Err(Error::InvalidDnsName)
        }
    }
}

impl AsRef<str> for DnsName<'_> {
    fn as_ref(&self) -> &str {
        self.0
    }
}

impl fmt::Display for DnsName<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl PartialEq for DnsName<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.key().eq_ignore_ascii_case(other.key())
    }
}

impl Eq for DnsName<'_> {}

impl Hash for DnsName<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for b in self.key() {
            state.write_u8(b.to_ascii_lowercase());
        }
        // a byte no name contains ends the sequence, as `str` hashing does
        state.write_u8(0xff);
    }
}

// where a name comes from decides which extra forms it may take
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    // the name the client asks for: may end with a dot
    Reference,
    // a dNSName entry of a certificate: may start with a wildcard label
    Presented,
    // the base of a dNSName constraint: may be empty or start with a dot
    Constraint,
}

const MAX_NAME: usize = 253;
const MAX_LABEL: usize = 63;

fn strip_root(name: &[u8]) -> &[u8] {
    name.strip_suffix(b".").unwrap_or(name)
}

pub(super) fn is_valid(name: &[u8], role: Role) -> bool {
    let mut name = match role {
        Role::Reference => strip_root(name),
        Role::Presented | Role::Constraint => name,
    };
    if name.len() > MAX_NAME {
        return false;
    }
    let mut wildcard = false;
    match role {
        Role::Reference => {}
        Role::Presented => {
            if let Some(rest) = name.strip_prefix(b"*.") {
                name = rest;
                wildcard = true;
            }
        }
        Role::Constraint => {
            if name.is_empty() {
                return true;
            }
            name = name.strip_prefix(b".").unwrap_or(name);
        }
    }
    let mut labels = 0usize;
    let mut last_all_digits = false;
    for label in name.split(|&b| b == b'.') {
        if !is_valid_label(label) {
            return false;
        }
        last_all_digits = label.iter().all(u8::is_ascii_digit);
        labels += 1;
    }
    // a wildcard needs two labels after it (RFC 9525 §6.3)
    !last_all_digits && (!wildcard || labels >= 2)
}

fn is_valid_label(label: &[u8]) -> bool {
    (1..=MAX_LABEL).contains(&label.len())
        && label.first() != Some(&b'-')
        && label.last() != Some(&b'-')
        && label
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

// `presented` as found in the certificate, `reference` as the client gave
// it; an invalid presented name matches nothing
pub(super) fn matches_reference(presented: &[u8], reference: &[u8]) -> bool {
    if !is_valid(presented, Role::Presented) {
        return false;
    }
    let reference = strip_root(reference);
    match presented.strip_prefix(b"*.") {
        None => presented.eq_ignore_ascii_case(reference),
        // the wildcard stands for exactly the first label of the reference
        Some(rest) => match reference.iter().position(|&b| b == b'.') {
            Some(dot) => reference[dot + 1..].eq_ignore_ascii_case(rest),
            None => false,
        },
    }
}

// whether `name` lies in the subtree of `base`: `example.com` covers itself
// and every name below it, `.example.com` only the names below it, and the
// empty base covers everything; labels are whole, so `example.com` does not
// cover `badexample.com`
fn in_subtree(name: &[u8], base: &[u8]) -> bool {
    if base.is_empty() {
        return true;
    }
    let below = |base: &[u8]| {
        name.len() > base.len()
            && name[name.len() - base.len()..].eq_ignore_ascii_case(base)
            && name[name.len() - base.len() - 1] == b'.'
    };
    match base.strip_prefix(b".") {
        Some(base) => below(base),
        None => name.eq_ignore_ascii_case(base) || below(base),
    }
}

// a presented name against a constraint base, both already validated.
// A wildcard name stands for every name with one label in place of `*`:
// it is permitted only when all of those are, and excluded when any of
// them is, so `*.example.com` falls under an exclusion of
// `bad.example.com`
pub(super) fn matches_constraint(presented: &[u8], base: &[u8], excluded: bool) -> bool {
    let Some(rest) = presented.strip_prefix(b"*.") else {
        return in_subtree(presented, base);
    };
    // every `x.rest` is below `base` (with or without its dot) exactly when
    // `rest` is `base` or below it
    let bare = base.strip_prefix(b".").unwrap_or(base);
    if in_subtree(rest, bare) {
        return true;
    }
    // otherwise only a base of the form `label.rest`, without the dot, is
    // the expansion of a single label
    excluded
        && !base.starts_with(b".")
        && base.len() > rest.len() + 1
        && base[base.len() - rest.len()..].eq_ignore_ascii_case(rest)
        && base[base.len() - rest.len() - 1] == b'.'
        && !base[..base.len() - rest.len() - 1].contains(&b'.')
}
