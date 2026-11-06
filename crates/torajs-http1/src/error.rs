//! The errors parsing and encoding return.

use core::fmt;

/// Why bytes received are not a valid HTTP/1.x message.
///
/// A server answering one of these sends `400 Bad Request` and closes the
/// connection; RFC 9112 leaves no way to resynchronise a byte stream after
/// a framing error.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// A line ends in a bare LF, or has a CR that is not followed by LF.
    InvalidLineEnding,
    /// The request line is not `method SP request-target SP version`.
    InvalidRequestLine,
    /// The method is empty or not a token.
    InvalidMethod,
    /// The request target is empty or has a byte outside visible ASCII.
    InvalidTarget,
    /// The status line is not `version SP 3DIGIT [SP reason]`, or the
    /// reason phrase has a control character.
    InvalidStatusLine,
    /// The version is not `HTTP/` followed by two digits around a dot.
    InvalidVersion,
    /// A well-formed version whose major number is not 1. A higher minor
    /// number (`HTTP/1.2`) reads as `HTTP/1.1` (RFC 9110 §2.5).
    UnsupportedVersion,
    /// A field line has no colon, or its name is empty, is not a token,
    /// or is followed by whitespace before the colon (RFC 9112 §5.1).
    InvalidHeaderName,
    /// A field value has NUL, CR, LF or another control character other
    /// than horizontal tab.
    InvalidHeaderValue,
    /// A line starts with whitespace: obsolete line folding (RFC 9112
    /// §5.2), or whitespace before the first field line (§2.2).
    ObsoleteLineFolding,
    /// The head is longer than the limit before its terminating empty line.
    HeadTooLarge,
    /// `Content-Length` is not a decimal number, or its values disagree.
    InvalidContentLength,
    /// Both `Content-Length` and `Transfer-Encoding` are present
    /// (RFC 9112 §6.3).
    ContentLengthWithTransferEncoding,
    /// A request's `Transfer-Encoding` does not end in `chunked`, or a
    /// message's `chunked` coding has parameters, which RFC 9112 §7.1
    /// defines none of.
    UnsupportedTransferCoding,
    /// A chunk size is missing, is not hexadecimal, or overflows `u64`.
    InvalidChunkSize,
    /// Chunk data is not followed by CRLF, or a chunk extension or trailer
    /// line has a bare LF.
    InvalidChunk,
    /// The extensions of one chunk are longer than
    /// [`Limits::max_chunk_ext_len`](crate::Limits::max_chunk_ext_len).
    ChunkExtensionTooLarge,
    /// The trailer section is longer than
    /// [`Limits::max_trailer_len`](crate::Limits::max_trailer_len).
    TrailersTooLarge,
    /// The connection ended before the body did.
    BodyTruncated,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::InvalidLineEnding => "line not terminated by CRLF",
            Error::InvalidRequestLine => "invalid request line",
            Error::InvalidMethod => "invalid method",
            Error::InvalidTarget => "invalid request target",
            Error::InvalidStatusLine => "invalid status line",
            Error::InvalidVersion => "invalid HTTP version",
            Error::UnsupportedVersion => "unsupported HTTP version",
            Error::InvalidHeaderName => "invalid header field name",
            Error::InvalidHeaderValue => "invalid header field value",
            Error::ObsoleteLineFolding => "obsolete line folding",
            Error::HeadTooLarge => "message head too large",
            Error::InvalidContentLength => "invalid Content-Length",
            Error::ContentLengthWithTransferEncoding => "both Content-Length and Transfer-Encoding",
            Error::UnsupportedTransferCoding => "unsupported transfer coding",
            Error::InvalidChunkSize => "invalid chunk size",
            Error::InvalidChunk => "invalid chunk framing",
            Error::ChunkExtensionTooLarge => "chunk extensions too large",
            Error::TrailersTooLarge => "trailer section too large",
            Error::BodyTruncated => "connection closed before the body ended",
        })
    }
}

impl core::error::Error for Error {}

/// Why a message could not be encoded: a part that would not parse back
/// as the same message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EncodeError {
    /// The method is empty or not a token.
    InvalidMethod,
    /// The request target is empty or has a byte outside visible ASCII.
    InvalidTarget,
    /// The status code is not in `100..=999`.
    InvalidStatus,
    /// The reason phrase has a control character other than horizontal tab.
    InvalidReason,
    /// A field name is empty or not a token.
    InvalidHeaderName,
    /// A field value has NUL, CR, LF or another control character other
    /// than horizontal tab.
    InvalidHeaderValue,
    /// `Content-Length` or `Transfer-Encoding` was passed as a header
    /// while the framing argument also writes one.
    FramingHeader,
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            EncodeError::InvalidMethod => "invalid method",
            EncodeError::InvalidTarget => "invalid request target",
            EncodeError::InvalidStatus => "status code out of range",
            EncodeError::InvalidReason => "invalid reason phrase",
            EncodeError::InvalidHeaderName => "invalid header field name",
            EncodeError::InvalidHeaderValue => "invalid header field value",
            EncodeError::FramingHeader => "framing header given twice",
        })
    }
}

impl core::error::Error for EncodeError {}
