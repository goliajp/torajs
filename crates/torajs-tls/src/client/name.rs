//! [`DnsName`], the host name a client sends in `server_name`.

use core::fmt;
use core::hash::{Hash, Hasher};

use crate::error::Error;

/// A DNS host name in the form `server_name` carries (RFC 6066 §3): ASCII
/// labels of letters, digits, hyphens and underscores, separated by dots,
/// without a trailing dot.
///
/// IP address literals are refused, since RFC 6066 does not allow them in
/// `server_name`; a client connecting to an address sends no name. A
/// single trailing dot is accepted and dropped.
///
/// Names compare and hash without regard to ASCII case, as DNS names do
/// (RFC 4343); [`as_str`](Self::as_str) keeps the case they were given in.
///
/// ```
/// use torajs_tls::Error;
/// use torajs_tls::client::DnsName;
///
/// assert_eq!(DnsName::new("example.com.")?.as_str(), "example.com");
/// assert_eq!(DnsName::new("Example.COM")?, DnsName::try_from("example.com")?);
/// assert_eq!(DnsName::new("192.0.2.1"), Err(Error::InvalidServerName));
/// assert_eq!(DnsName::new("::1"), Err(Error::InvalidServerName));
/// # Ok::<(), Error>(())
/// ```
#[derive(Clone, Copy)]
pub struct DnsName<'a>(&'a str);

/// Longest name: 253 characters, the 255 bytes of a wire-format name less
/// its first length byte and the root label.
pub(crate) const MAX_NAME_LEN: usize = 253;

/// Longest label (RFC 1035 §2.3.4).
const MAX_LABEL_LEN: usize = 63;

impl<'a> DnsName<'a> {
    /// Checks `name` and wraps it.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidServerName`] when `name` is empty or longer than
    /// 253 characters, has an empty label or one longer than 63
    /// characters, a character other than ASCII letters, digits, `-` and
    /// `_`, a label that starts or ends with `-`, or a last label of
    /// digits only (an IPv4 address or a name no resolver can look up).
    pub fn new(name: &'a str) -> Result<Self, Error> {
        let name = name.strip_suffix('.').unwrap_or(name);
        if name.is_empty() || name.len() > MAX_NAME_LEN {
            return Err(Error::InvalidServerName);
        }
        if !name.split('.').all(valid_label) {
            return Err(Error::InvalidServerName);
        }
        let last = name.rsplit('.').next().unwrap_or(name);
        if last.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Error::InvalidServerName);
        }
        Ok(DnsName(name))
    }

    /// The name, without a trailing dot, in the case it was given in.
    #[must_use]
    pub const fn as_str(&self) -> &'a str {
        self.0
    }
}

fn valid_label(label: &str) -> bool {
    let bytes = label.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= MAX_LABEL_LEN
        && bytes
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        && bytes.first() != Some(&b'-')
        && bytes.last() != Some(&b'-')
}

impl PartialEq for DnsName<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(other.0)
    }
}

impl Eq for DnsName<'_> {}

impl Hash for DnsName<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_usize(self.0.len());
        for b in self.0.bytes() {
            state.write_u8(b.to_ascii_lowercase());
        }
    }
}

impl<'a> TryFrom<&'a str> for DnsName<'a> {
    type Error = Error;

    /// As [`DnsName::new`].
    fn try_from(name: &'a str) -> Result<Self, Error> {
        DnsName::new(name)
    }
}

impl AsRef<str> for DnsName<'_> {
    fn as_ref(&self) -> &str {
        self.0
    }
}

impl fmt::Debug for DnsName<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("DnsName").field(&self.0).finish()
    }
}

impl fmt::Display for DnsName<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
