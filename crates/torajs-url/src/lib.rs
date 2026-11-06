//! URL parsing as the [WHATWG URL Standard] defines it, for `no_std`
//! targets with an allocator.
//!
//! [`Url::parse`] runs the standard's basic URL parser, with an optional
//! base URL, and keeps the result as one serialized string plus the
//! offsets of its components, so the getters ([`Url::href`],
//! [`Url::pathname`], …) are slices of it and return what the `URL`
//! interface's attributes of the same names return. The setters
//! ([`Url::set_pathname`], …) do what assigning those attributes does.
//!
//! | item | contents |
//! |---|---|
//! | [`Url`] | a parsed URL, its getters and setters |
//! | [`Origin`] | a URL's origin, from [`Url::origin`] |
//! | [`ParseError`] | why an input is not a URL |
//! | [`percent`] | the percent-encode sets and percent-encoding / decoding |
//! | [`form`] | `application/x-www-form-urlencoded` parsing and serializing |
//!
//! The crate has no dependencies, uses no `unsafe` code and does no I/O.
//! Domains go through the ASCII part of "domain to ASCII" only: a host
//! that is not ASCII after percent-decoding, or that has a label starting
//! with `xn--`, needs UTS #46 processing, which this crate does not do,
//! and is reported as [`ParseError::IdnaUnsupported`] rather than
//! accepted or rejected on a guess.
//!
//! ```
//! use torajs_url::Url;
//!
//! let base = Url::parse("https://user@example.com:8080/a/b?q#f", None)?;
//! let url = Url::parse("../c?x=1#top", Some(&base))?;
//! assert_eq!(url.href(), "https://user@example.com:8080/c?x=1#top");
//! assert_eq!(url.host(), "example.com:8080");
//! assert_eq!(url.pathname(), "/c");
//! assert_eq!(url.search(), "?x=1");
//! assert_eq!(url.origin()?.to_string(), "https://example.com:8080");
//!
//! let ip = Url::parse("http://0x7f.1/", None)?;
//! assert_eq!(ip.hostname(), "127.0.0.1");
//! # Ok::<(), torajs_url::ParseError>(())
//! ```
//!
//! [WHATWG URL Standard]: https://url.spec.whatwg.org/

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod error;
pub mod form;
mod getters;
mod host;
mod origin;
mod parser;
pub mod percent;
mod serialize;
mod setters;

use alloc::string::String;
use core::fmt;
use core::str::FromStr;

pub use error::ParseError;
pub use origin::Origin;
use serialize::Record;

/// A parsed URL, held as its serialization (the `href`).
///
/// Two URLs are equal when their serializations are equal.
#[derive(Clone)]
pub struct Url {
    serialization: String,
    /// Offset of the `:` after the scheme.
    scheme_end: usize,
    username_end: usize,
    host_start: usize,
    host_end: usize,
    /// Offset of the pathname; a URL without a host may have `/.` in front
    /// of it.
    path_start: usize,
    /// Offset of the `?`, if the URL has a query.
    query_start: Option<usize>,
    /// Offset of the `#`, if the URL has a fragment.
    fragment_start: Option<usize>,
    port: Option<u16>,
    has_host: bool,
    opaque_path: bool,
}

impl Url {
    /// Parses `input` as a URL, resolving it against `base` if given; the
    /// `URL` constructor's `new URL(input, base)`.
    ///
    /// # Errors
    ///
    /// Every variant but the last means the input is not a URL:
    ///
    /// - [`ParseError::MissingScheme`]: `input` has no scheme and `base`
    ///   is `None`, or `base` has an opaque path and `input` is not a
    ///   fragment (`#…`).
    /// - [`ParseError::HostMissing`]: a special URL with an empty host
    ///   (`http://`, `http://:80/`), or credentials with no host after
    ///   them (`foo://user@/`).
    /// - [`ParseError::InvalidPort`]: the port has a code point that is
    ///   not a digit (`http://a:8x/`) or is above 65535.
    /// - [`ParseError::ForbiddenHostCodePoint`]: the host has a forbidden
    ///   host code point, or a domain has a forbidden domain code point,
    ///   also after percent-decoding (`http://a%25b/`).
    /// - [`ParseError::InvalidIpv4`]: the domain ends in a number but is
    ///   not an IPv4 address (`http://1.2.3.256/`).
    /// - [`ParseError::InvalidIpv6`]: the host starts with `[` but is not
    ///   a bracketed IPv6 address (`http://[1::2::3]/`).
    /// - [`ParseError::InvalidDomain`]: the domain is not UTF-8 after
    ///   percent-decoding (`http://%ff/`).
    ///
    /// [`ParseError::IdnaUnsupported`] does not mean the input is invalid:
    /// the domain needs UTS #46 processing (it is not ASCII after
    /// percent-decoding, or has a label starting with `xn--`), so the
    /// result is undecided. It is returned only after the checks whose
    /// result UTS #46 cannot change: an ASCII forbidden domain code point
    /// that UTS #46 keeps (any but a `<` or `>` that a non-ASCII mark could
    /// compose with), or bytes that are not UTF-8, still give their own
    /// errors.
    ///
    /// # Examples
    ///
    /// ```
    /// use torajs_url::{ParseError, Url};
    ///
    /// let url = Url::parse("HTTPS://Example.COM:443/a/../b?q#f", None)?;
    /// assert_eq!(url.href(), "https://example.com/b?q#f");
    /// assert_eq!(Url::parse("c", Some(&url))?.href(), "https://example.com/c");
    ///
    /// assert_eq!(Url::parse("/x", None), Err(ParseError::MissingScheme));
    /// assert_eq!(Url::parse("http://a:65536/", None), Err(ParseError::InvalidPort));
    /// assert_eq!(Url::parse("https://ü.com/", None), Err(ParseError::IdnaUnsupported));
    /// assert_eq!(Url::parse("https://ü<.com/", None), Err(ParseError::ForbiddenHostCodePoint));
    /// # Ok::<(), ParseError>(())
    /// ```
    pub fn parse(input: &str, base: Option<&Url>) -> Result<Url, ParseError> {
        let base = base.map(Record::from_url);
        let mut record = Record::new();
        parser::parse(input, base.as_ref(), &mut record)?;
        Ok(record.into_url())
    }

    /// The URL's origin; `URL.origin` is its serialization.
    ///
    /// A tuple origin for `ftp`, `http`, `https`, `ws` and `wss` URLs and
    /// for `blob` URLs wrapping an `http` or `https` URL; an opaque origin
    /// for the rest.
    ///
    /// # Errors
    ///
    /// [`ParseError::IdnaUnsupported`] when the URL is a `blob` URL whose
    /// inner URL has a domain that needs UTS #46 processing: the inner
    /// URL's host, and with it the origin, is undecided. No other error is
    /// returned; an inner URL that fails to parse gives an opaque origin.
    ///
    /// # Examples
    ///
    /// ```
    /// use torajs_url::{ParseError, Url};
    ///
    /// let blob = Url::parse("blob:https://example.com:443/id", None)?;
    /// assert_eq!(blob.origin()?.to_string(), "https://example.com");
    ///
    /// let idna = Url::parse("blob:https://ü.com/", None)?;
    /// assert_eq!(idna.origin().unwrap_err(), ParseError::IdnaUnsupported);
    /// # Ok::<(), ParseError>(())
    /// ```
    pub fn origin(&self) -> Result<Origin, ParseError> {
        origin::of(self)
    }
}

impl fmt::Debug for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Url").field(&self.serialization).finish()
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.serialization)
    }
}

impl PartialEq for Url {
    fn eq(&self, other: &Url) -> bool {
        self.serialization == other.serialization
    }
}

impl Eq for Url {}

impl core::hash::Hash for Url {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.serialization.hash(state);
    }
}

impl PartialOrd for Url {
    fn partial_cmp(&self, other: &Url) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Url {
    fn cmp(&self, other: &Url) -> core::cmp::Ordering {
        self.serialization.cmp(&other.serialization)
    }
}

impl FromStr for Url {
    type Err = ParseError;

    /// [`Url::parse`] without a base URL.
    fn from_str(s: &str) -> Result<Url, ParseError> {
        Url::parse(s, None)
    }
}

impl AsRef<str> for Url {
    fn as_ref(&self) -> &str {
        &self.serialization
    }
}

impl From<Url> for String {
    fn from(url: Url) -> String {
        url.serialization
    }
}
