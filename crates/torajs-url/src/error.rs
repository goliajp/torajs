//! The error [`crate::Url::parse`] returns.

use core::fmt;

/// Why an input is not a URL, or, for [`ParseError::IdnaUnsupported`],
/// why this crate cannot tell whether it is one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ParseError {
    /// No scheme, and no base URL it could be relative to.
    MissingScheme,
    /// The URL is special or has credentials, but the host is empty.
    HostMissing,
    /// The port is not a decimal number below 65536.
    InvalidPort,
    /// The host has a forbidden host code point (or, for a domain, a
    /// forbidden domain code point).
    ForbiddenHostCodePoint,
    /// The host ends in a number but is not a valid IPv4 address.
    InvalidIpv4,
    /// The host is in brackets but is not a valid IPv6 address.
    InvalidIpv6,
    /// The domain fails domain to ASCII: it is not UTF-8 after
    /// percent-decoding, or it is empty.
    InvalidDomain,
    /// The domain is not ASCII, or has a label starting with `xn--`, and
    /// needs UTS #46 processing, which this crate does not implement.
    ///
    /// Unlike the other variants this does not say the input is invalid:
    /// the result is undecided, and a parser with UTS #46 may accept it.
    IdnaUnsupported,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ParseError::MissingScheme => "relative URL without a base",
            ParseError::HostMissing => "empty host",
            ParseError::InvalidPort => "invalid port number",
            ParseError::ForbiddenHostCodePoint => "forbidden code point in host",
            ParseError::InvalidIpv4 => "invalid IPv4 address",
            ParseError::InvalidIpv6 => "invalid IPv6 address",
            ParseError::InvalidDomain => "invalid domain",
            ParseError::IdnaUnsupported => "domain needs IDNA processing, which is not supported",
        })
    }
}

impl core::error::Error for ParseError {}
