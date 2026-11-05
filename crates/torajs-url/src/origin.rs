//! A URL's origin (URL Standard §4.6) and its serialization (HTML's
//! serialization of an origin).

use alloc::string::String;
use core::fmt;

use crate::{ParseError, Url};

/// The origin of a URL, as [`Url::origin`] returns it.
///
/// `Origin` does not implement `PartialEq`: an opaque origin is the same
/// origin only as itself, so two [`Origin::Opaque`] values taken from two
/// URLs are different origins, which comparing the variants would call
/// equal. Two tuple origins are the same origin exactly when their
/// serializations are equal.
///
/// [`Display`](fmt::Display) writes the serialization that the `URL`
/// interface's `origin` attribute returns.
///
/// ```
/// use torajs_url::{Origin, Url};
///
/// let origin = Url::parse("https://example.com:8080/a", None)?.origin()?;
/// assert!(matches!(&origin, Origin::Tuple(s) if s == "https://example.com:8080"));
///
/// let opaque = Url::parse("data:text/plain,x", None)?.origin()?;
/// assert!(opaque.is_opaque());
/// assert_eq!(opaque.to_string(), "null");
/// # Ok::<(), torajs_url::ParseError>(())
/// ```
#[derive(Clone, Debug)]
pub enum Origin {
    /// An opaque origin; it serializes as `null`.
    Opaque,
    /// A tuple origin, held as its serialization `scheme://host[:port]`,
    /// the port left out when it is the scheme's default port.
    Tuple(String),
}

impl Origin {
    /// Whether the origin is opaque.
    ///
    /// ```
    /// use torajs_url::Url;
    ///
    /// assert!(Url::parse("file:///tmp/x", None)?.origin()?.is_opaque());
    /// assert!(!Url::parse("http://example.com/", None)?.origin()?.is_opaque());
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn is_opaque(&self) -> bool {
        matches!(self, Origin::Opaque)
    }
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Origin::Opaque => f.write_str("null"),
            Origin::Tuple(s) => f.write_str(s),
        }
    }
}

/// The origin of `url`; an error only when `url` is a `blob` URL whose
/// inner URL's host needs UTS #46 processing.
pub(crate) fn of(url: &Url) -> Result<Origin, ParseError> {
    match url.scheme() {
        "ftp" | "http" | "https" | "ws" | "wss" => {
            let mut out = String::with_capacity(url.scheme().len() + 3 + url.host().len());
            out.push_str(url.scheme());
            out.push_str("://");
            out.push_str(url.host());
            Ok(Origin::Tuple(out))
        }
        "blob" => match Url::parse(url.pathname(), None) {
            Ok(inner) if matches!(inner.scheme(), "http" | "https" | "file") => of(&inner),
            // the inner URL's host is not decided, so neither is the origin
            Err(ParseError::IdnaUnsupported) => Err(ParseError::IdnaUnsupported),
            _ => Ok(Origin::Opaque),
        },
        _ => Ok(Origin::Opaque),
    }
}
