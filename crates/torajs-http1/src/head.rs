//! Request and response heads: the start line, the field lines and the
//! framing they imply (RFC 9112 §2 to §6).

use alloc::string::String;
use alloc::vec::Vec;

use crate::framing::{Declared, framing};
use crate::lines::{RawHead, parse_head, request_line, status_line};
use crate::{BodyKind, Error, Headers, Progress, Version};

/// Bounds on what a parser accepts before giving up.
///
/// A body's content is not bounded here: [`BodyDecoder`] hands every byte
/// of it on and the caller counts them. What is bounded is what the
/// decoder reads past without handing on, so that a peer cannot keep a
/// connection reading while the content stays small.
///
/// [`BodyDecoder`]: crate::BodyDecoder
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Limits {
    /// The most bytes a head may take, its empty line included.
    pub max_head_len: usize,
    /// The most bytes the extensions of one chunk may take, from the `;`
    /// after its size up to the CRLF that ends the size line.
    pub max_chunk_ext_len: usize,
    /// The most bytes the trailer section of a chunked body may take: its
    /// field lines with their CRLFs, the final empty line not included.
    pub max_trailer_len: usize,
}

impl Limits {
    /// 16 KiB of head, of one chunk's extensions and of trailer fields:
    /// the default of Node's `--max-http-header-size` and the chunk
    /// extension bound Node added for CVE-2024-22019.
    pub const fn new() -> Limits {
        Limits {
            max_head_len: 16 * 1024,
            max_chunk_ext_len: 16 * 1024,
            max_trailer_len: 16 * 1024,
        }
    }

    /// These limits with the head bound set to `len` bytes.
    pub const fn max_head_len(self, len: usize) -> Limits {
        Limits {
            max_head_len: len,
            ..self
        }
    }

    /// These limits with the bound on one chunk's extensions set to
    /// `len` bytes.
    pub const fn max_chunk_ext_len(self, len: usize) -> Limits {
        Limits {
            max_chunk_ext_len: len,
            ..self
        }
    }

    /// These limits with the trailer section bound set to `len` bytes.
    pub const fn max_trailer_len(self, len: usize) -> Limits {
        Limits {
            max_trailer_len: len,
            ..self
        }
    }
}

impl Default for Limits {
    fn default() -> Limits {
        Limits::new()
    }
}

/// A parsed request line and its field lines.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RequestHead {
    method: String,
    target: String,
    version: Version,
    headers: Headers,
    body: BodyKind,
}

impl RequestHead {
    /// Parse a request head from the start of `buf`.
    ///
    /// [`Progress::Incomplete`] asks for more bytes: call again with
    /// `buf` extended. Empty lines before the request line are skipped
    /// (RFC 9112 §2.2) and counted in `consumed`.
    ///
    /// ```
    /// use torajs_http1::{BodyKind, Limits, Progress, RequestHead};
    ///
    /// let buf = b"GET /hello.txt HTTP/1.1\r\nHost: www.example.com\r\n\r\n";
    /// assert_eq!(RequestHead::parse(&buf[..20], &Limits::new())?, Progress::Incomplete);
    /// let Progress::Complete { consumed, value: head } = RequestHead::parse(buf, &Limits::new())?
    /// else { unreachable!() };
    /// assert_eq!(consumed, buf.len());
    /// assert_eq!((head.method(), head.target()), ("GET", "/hello.txt"));
    /// assert_eq!(head.headers().get("host"), Some(&b"www.example.com"[..]));
    /// assert_eq!(head.body_kind(), BodyKind::Length(0));
    /// assert!(head.keep_alive());
    /// # Ok::<(), torajs_http1::Error>(())
    /// ```
    pub fn parse(buf: &[u8], limits: &Limits) -> Result<Progress<RequestHead>, Error> {
        let Some(RawHead {
            start: (method, target, version),
            headers,
            consumed,
        }) = parse_head(buf, limits, true, request_line)?
        else {
            return Ok(Progress::Incomplete);
        };
        let body = match framing(&headers)? {
            Declared::Absent => BodyKind::Length(0),
            Declared::Length(n) => BodyKind::Length(n),
            Declared::Chunked => BodyKind::Chunked,
            Declared::Other => return Err(Error::UnsupportedTransferCoding),
        };
        let value = RequestHead {
            method,
            target,
            version,
            headers,
            body,
        };
        Ok(Progress::Complete { consumed, value })
    }

    /// The method, case-sensitive as RFC 9110 §9.1 defines it.
    pub fn method(&self) -> &str {
        &self.method
    }

    /// The request target as received (origin, absolute, authority or
    /// asterisk form).
    pub fn target(&self) -> &str {
        &self.target
    }

    /// The protocol version of the request line.
    pub fn version(&self) -> Version {
        self.version
    }

    /// The field lines.
    pub fn headers(&self) -> &Headers {
        &self.headers
    }

    /// How the body that follows the head is delimited.
    pub fn body_kind(&self) -> BodyKind {
        self.body
    }

    /// The value of the `Host` field when the head has exactly one `Host`
    /// field line; `None` when it has none or more than one.
    ///
    /// RFC 9112 §3.2 has a server answer `400 Bad Request` to an HTTP/1.1
    /// request without `Host`, and to any request with more than one
    /// `Host` field line or with a value that is not `uri-host [":"
    /// port]`. The parser accepts all of these, so that a head can be read
    /// whatever the reader does with it; a server makes the checks:
    /// `None` here for an HTTP/1.1 request, or more than one value from
    /// `headers().get_all("host")` for any version, is a 400, and the
    /// value's syntax is the server's to check against what it serves.
    ///
    /// ```
    /// use torajs_http1::{Limits, Progress, RequestHead};
    ///
    /// let one = b"GET / HTTP/1.1\r\nHost: a.example:8080\r\n\r\n";
    /// let two = b"GET / HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n";
    /// for (buf, want) in [(&one[..], Some(&b"a.example:8080"[..])), (&two[..], None)] {
    ///     let Progress::Complete { value: head, .. } = RequestHead::parse(buf, &Limits::new())?
    ///     else { unreachable!() };
    ///     assert_eq!(head.host(), want);
    /// }
    /// # Ok::<(), torajs_http1::Error>(())
    /// ```
    pub fn host(&self) -> Option<&[u8]> {
        let mut all = self.headers.get_all("host");
        let first = all.next()?;
        all.next().is_none().then_some(first)
    }

    /// Whether the connection stays open after this request's response:
    /// HTTP/1.1 unless `Connection: close`; HTTP/1.0 only with
    /// `Connection: keep-alive`, and never when it carries
    /// `Transfer-Encoding` (RFC 9112 §6.1).
    pub fn keep_alive(&self) -> bool {
        match self.version {
            Version::Http11 => !self.headers.has_token("connection", "close"),
            Version::Http10 => {
                self.body != BodyKind::Chunked
                    && self.headers.has_token("connection", "keep-alive")
                    && !self.headers.has_token("connection", "close")
            }
        }
    }
}

/// A parsed status line and its field lines.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ResponseHead {
    version: Version,
    status: u16,
    reason: Vec<u8>,
    headers: Headers,
    framing: Declared,
}

impl ResponseHead {
    /// Parse a response head from the start of `buf`; see
    /// [`RequestHead::parse`] for the protocol of [`Progress`].
    ///
    /// ```
    /// use torajs_http1::{BodyKind, Limits, Progress, ResponseHead};
    ///
    /// let buf = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n";
    /// let Progress::Complete { value: head, .. } = ResponseHead::parse(buf, &Limits::new())?
    /// else { unreachable!() };
    /// assert_eq!((head.status(), head.reason()), (200, &b"OK"[..]));
    /// assert_eq!(head.body_kind("GET"), BodyKind::Chunked);
    /// assert_eq!(head.body_kind("HEAD"), BodyKind::Length(0));
    /// # Ok::<(), torajs_http1::Error>(())
    /// ```
    pub fn parse(buf: &[u8], limits: &Limits) -> Result<Progress<ResponseHead>, Error> {
        let Some(RawHead {
            start: (version, status, reason),
            headers,
            consumed,
        }) = parse_head(buf, limits, false, status_line)?
        else {
            return Ok(Progress::Incomplete);
        };
        let value = ResponseHead {
            version,
            status,
            reason,
            framing: framing(&headers)?,
            headers,
        };
        Ok(Progress::Complete { consumed, value })
    }

    /// The protocol version of the status line.
    pub fn version(&self) -> Version {
        self.version
    }

    /// The three-digit status code.
    pub fn status(&self) -> u16 {
        self.status
    }

    /// The reason phrase, possibly empty; clients should ignore it.
    pub fn reason(&self) -> &[u8] {
        &self.reason
    }

    /// The field lines.
    pub fn headers(&self) -> &Headers {
        &self.headers
    }

    /// How the body is delimited, given the method of the request this
    /// answers (RFC 9112 §6.3): none after `HEAD`, after a 2xx to
    /// `CONNECT`, or with status 1xx, 204 or 304; otherwise as the headers
    /// say, and up to the end of the connection when they say nothing or
    /// name a final coding other than `chunked`.
    pub fn body_kind(&self, request_method: &str) -> BodyKind {
        let s = self.status;
        if request_method == "HEAD"
            || (request_method == "CONNECT" && (200..300).contains(&s))
            || (100..200).contains(&s)
            || s == 204
            || s == 304
        {
            return BodyKind::Length(0);
        }
        match self.framing {
            Declared::Length(n) => BodyKind::Length(n),
            Declared::Chunked => BodyKind::Chunked,
            Declared::Absent | Declared::Other => BodyKind::UntilClose,
        }
    }

    /// Whether the server keeps the connection open after this response,
    /// by its version and `Connection` field; never for an HTTP/1.0
    /// response that carries `Transfer-Encoding`, whose framing RFC 9112
    /// §6.1 says to treat as faulty. A body of kind
    /// [`BodyKind::UntilClose`] ends the connection whatever this says.
    pub fn keep_alive(&self) -> bool {
        match self.version {
            Version::Http11 => !self.headers.has_token("connection", "close"),
            Version::Http10 => {
                !matches!(self.framing, Declared::Chunked | Declared::Other)
                    && self.headers.has_token("connection", "keep-alive")
                    && !self.headers.has_token("connection", "close")
            }
        }
    }
}
