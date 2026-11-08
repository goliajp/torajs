//! HTTP/1.0 and HTTP/1.1 messages as [RFC 9112] defines them, for
//! `no_std` targets with an allocator.
//!
//! | item | contents |
//! |---|---|
//! | [`RequestHead`], [`ResponseHead`] | a parsed start line and its field lines |
//! | [`Headers`], [`Header`] | field lines, looked up without regard to case |
//! | [`BodyKind`], [`BodyDecoder`] | how a body is delimited, and reading it |
//! | [`encode_response_head`], [`encode_request_head`], [`encode_chunk`] | writing messages |
//! | [`Error`], [`EncodeError`] | why bytes are not a message, or a message cannot be written |
//!
//! Parsing is incremental: a call gets the bytes received so far and
//! answers [`Progress::Incomplete`] until a whole head (or the body)
//! is there, then [`Progress::Complete`] with the number of bytes it
//! took. Splitting the same bytes differently never changes the result.
//! Parsing is strict where RFC 9112 lets a recipient choose: lines end in
//! CRLF, obsolete line folding is rejected, and `Content-Length` together
//! with `Transfer-Encoding` is an error rather than a guess.
//!
//! What the parser reads past without handing on is bounded by
//! [`Limits`]: the head, one chunk's extensions and a chunked body's
//! trailer section, 16 KiB each by default. A body's content is not: the
//! caller counts what [`BodyDecoder`] appends. Checks that depend on what
//! a server serves are the caller's too, among them the `Host` field a
//! server must answer `400` for when an HTTP/1.1 request lacks it or any
//! request repeats it (RFC 9112 §3.2, see [`RequestHead::host`]).
//!
//! The crate has no dependencies, uses no `unsafe` code, and does no
//! I/O and no timekeeping.
//!
//! ```
//! use torajs_http1::{BodyDecoder, Framing, Limits, Progress, RequestHead, Version};
//! use torajs_http1::{encode_chunk, encode_last_chunk, encode_response_head};
//!
//! let input = b"POST /echo HTTP/1.1\r\nHost: a\r\nContent-Length: 5\r\n\r\nhello";
//! let Progress::Complete { consumed, value: req } = RequestHead::parse(input, &Limits::new())?
//! else { unreachable!() };
//! let mut body = Vec::new();
//! BodyDecoder::new(req.body_kind()).decode(&input[consumed..], &mut body)?;
//! assert_eq!(body, b"hello");
//!
//! let mut out = Vec::new();
//! encode_response_head(&mut out, Version::Http11, 200, "OK", &[], Framing::Chunked).unwrap();
//! encode_chunk(&mut out, &body);
//! encode_last_chunk(&mut out);
//! assert_eq!(
//!     out,
//!     b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n"
//! );
//! # Ok::<(), torajs_http1::Error>(())
//! ```
//!
//! [RFC 9112]: https://www.rfc-editor.org/rfc/rfc9112

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod body;
mod encode;
mod error;
mod framing;
mod head;
mod headers;
mod lines;
mod syntax;

pub use body::BodyDecoder;
pub use encode::{
    Framing, encode_chunk, encode_last_chunk, encode_request_head, encode_response_head,
};
pub use error::{EncodeError, Error};
pub use head::{Limits, RequestHead, ResponseHead};
pub use headers::{Header, Headers};

/// The outcome of a parse that did not fail.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Progress<T> {
    /// More bytes are needed.
    Incomplete,
    /// Done after the first `consumed` bytes of the input.
    Complete {
        /// How many input bytes the parsed item took.
        consumed: usize,
        /// The parsed item.
        value: T,
    },
}

/// The protocol versions this crate reads and writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Version {
    /// `HTTP/1.0`.
    Http10,
    /// `HTTP/1.1`.
    Http11,
}

impl Version {
    /// `"HTTP/1.0"` or `"HTTP/1.1"`.
    pub fn as_str(self) -> &'static str {
        match self {
            Version::Http10 => "HTTP/1.0",
            Version::Http11 => "HTTP/1.1",
        }
    }
}

/// How a message's body is delimited (RFC 9112 §6.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BodyKind {
    /// Exactly this many bytes; zero for no body.
    Length(u64),
    /// The chunked transfer coding.
    Chunked,
    /// Everything up to the end of the connection (responses only).
    UntilClose,
}
