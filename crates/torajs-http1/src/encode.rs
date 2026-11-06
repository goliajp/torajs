//! Writing heads and chunked bodies.

use alloc::vec::Vec;

use crate::syntax::{is_field_byte, is_target, is_token};
use crate::{EncodeError, Version};

/// How an encoded message delimits its body; the encoder writes the
/// matching field line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Framing {
    /// `Content-Length: n`.
    Length(u64),
    /// `Transfer-Encoding: chunked`; write the body with [`encode_chunk`]
    /// and end it with [`encode_last_chunk`].
    Chunked,
    /// No framing field: the headers given say it, or the message has no
    /// body, or (a response only) the connection's end delimits it.
    Unframed,
}

/// Append a status line and field lines to `out`, then the field line
/// `framing` asks for and the empty line. Nothing is appended on error.
///
/// A `Date` field, if wanted, is one of `headers`: this crate keeps no
/// clock.
///
/// ```
/// use torajs_http1::{Framing, Version, encode_response_head};
///
/// let mut out = Vec::new();
/// let headers: &[(&str, &[u8])] = &[("Content-Type", b"text/plain")];
/// encode_response_head(&mut out, Version::Http11, 200, "OK", headers, Framing::Length(5))?;
/// assert_eq!(out, b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 5\r\n\r\n");
/// # Ok::<(), torajs_http1::EncodeError>(())
/// ```
pub fn encode_response_head(
    out: &mut Vec<u8>,
    version: Version,
    status: u16,
    reason: &str,
    headers: &[(&str, &[u8])],
    framing: Framing,
) -> Result<(), EncodeError> {
    if !(100..=999).contains(&status) {
        return Err(EncodeError::InvalidStatus);
    }
    if !reason.bytes().all(is_field_byte) {
        return Err(EncodeError::InvalidReason);
    }
    check_headers(headers, framing)?;
    out.extend_from_slice(version.as_str().as_bytes());
    out.push(b' ');
    push_decimal(out, u64::from(status));
    out.push(b' ');
    out.extend_from_slice(reason.as_bytes());
    out.extend_from_slice(b"\r\n");
    push_fields(out, headers, framing);
    Ok(())
}

/// Append a request line and field lines to `out`, as
/// [`encode_response_head`] does for a response.
///
/// ```
/// use torajs_http1::{Framing, Version, encode_request_head};
///
/// let mut out = Vec::new();
/// let headers: &[(&str, &[u8])] = &[("Host", b"127.0.0.1:8080")];
/// encode_request_head(&mut out, "POST", "/echo", Version::Http11, headers, Framing::Chunked)?;
/// assert_eq!(
///     out,
///     b"POST /echo HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nTransfer-Encoding: chunked\r\n\r\n"
/// );
/// # Ok::<(), torajs_http1::EncodeError>(())
/// ```
pub fn encode_request_head(
    out: &mut Vec<u8>,
    method: &str,
    target: &str,
    version: Version,
    headers: &[(&str, &[u8])],
    framing: Framing,
) -> Result<(), EncodeError> {
    if !is_token(method.as_bytes()) {
        return Err(EncodeError::InvalidMethod);
    }
    if !is_target(target.as_bytes()) {
        return Err(EncodeError::InvalidTarget);
    }
    check_headers(headers, framing)?;
    out.extend_from_slice(method.as_bytes());
    out.push(b' ');
    out.extend_from_slice(target.as_bytes());
    out.push(b' ');
    out.extend_from_slice(version.as_str().as_bytes());
    out.extend_from_slice(b"\r\n");
    push_fields(out, headers, framing);
    Ok(())
}

/// Append `data` as one chunk. Empty data appends nothing: a chunk of
/// size zero would end the body.
pub fn encode_chunk(out: &mut Vec<u8>, data: &[u8]) {
    if data.is_empty() {
        return;
    }
    let size = data.len() as u64;
    let digits = (64 - size.leading_zeros()).div_ceil(4);
    for shift in (0..digits).rev() {
        out.push(b"0123456789abcdef"[((size >> (shift * 4)) & 0xf) as usize]);
    }
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(data);
    out.extend_from_slice(b"\r\n");
}

/// Append the last chunk and the empty trailer section that end a
/// chunked body.
pub fn encode_last_chunk(out: &mut Vec<u8>) {
    out.extend_from_slice(b"0\r\n\r\n");
}

fn check_headers(headers: &[(&str, &[u8])], framing: Framing) -> Result<(), EncodeError> {
    for &(name, value) in headers {
        if !is_token(name.as_bytes()) {
            return Err(EncodeError::InvalidHeaderName);
        }
        if !value.iter().all(|&b| is_field_byte(b)) {
            return Err(EncodeError::InvalidHeaderValue);
        }
        if framing != Framing::Unframed
            && (name.eq_ignore_ascii_case("content-length")
                || name.eq_ignore_ascii_case("transfer-encoding"))
        {
            return Err(EncodeError::FramingHeader);
        }
    }
    Ok(())
}

fn push_fields(out: &mut Vec<u8>, headers: &[(&str, &[u8])], framing: Framing) {
    for &(name, value) in headers {
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(b": ");
        out.extend_from_slice(value);
        out.extend_from_slice(b"\r\n");
    }
    match framing {
        Framing::Length(n) => {
            out.extend_from_slice(b"Content-Length: ");
            push_decimal(out, n);
            out.extend_from_slice(b"\r\n");
        }
        Framing::Chunked => out.extend_from_slice(b"Transfer-Encoding: chunked\r\n"),
        Framing::Unframed => {}
    }
    out.extend_from_slice(b"\r\n");
}

fn push_decimal(out: &mut Vec<u8>, mut n: u64) {
    let mut digits = [0u8; 20];
    let mut at = digits.len();
    loop {
        at -= 1;
        digits[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    out.extend_from_slice(&digits[at..]);
}
