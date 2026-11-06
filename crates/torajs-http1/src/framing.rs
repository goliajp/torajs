//! The body framing a head's fields declare (RFC 9112 §6.1 to §6.3).

use crate::syntax::{list_elements, trim_ows};
use crate::{Error, Headers};

/// How the headers frame a body, before the status code and the request
/// method are taken into account.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Declared {
    Absent,
    Length(u64),
    Chunked,
    /// `Transfer-Encoding` whose final coding is not `chunked`.
    Other,
}

pub(crate) fn framing(headers: &Headers) -> Result<Declared, Error> {
    let mut length = None;
    let mut any_length = false;
    for value in headers.get_all("content-length") {
        any_length = true;
        for e in list_elements(value) {
            let n = decimal(e).ok_or(Error::InvalidContentLength)?;
            if length.is_some_and(|m| m != n) {
                return Err(Error::InvalidContentLength);
            }
            length = Some(n);
        }
    }
    if headers.get("transfer-encoding").is_some() {
        if any_length {
            return Err(Error::ContentLengthWithTransferEncoding);
        }
        // `chunked` once and last; anything else cannot be delimited here
        let mut chunked_seen = 0;
        let mut last_chunked = false;
        let codings = headers.get_all("transfer-encoding").flat_map(list_elements);
        for element in codings {
            let mut parts = element.split(|&b| b == b';');
            let c = trim_ows(parts.next().unwrap_or(element));
            last_chunked = c.eq_ignore_ascii_case(b"chunked");
            // chunked defines no parameters (RFC 9112 §7.1)
            if last_chunked && parts.next().is_some() {
                return Err(Error::UnsupportedTransferCoding);
            }
            chunked_seen += usize::from(last_chunked);
        }
        return Ok(if last_chunked && chunked_seen == 1 {
            Declared::Chunked
        } else {
            Declared::Other
        });
    }
    match (any_length, length) {
        (false, _) => Ok(Declared::Absent),
        (true, Some(n)) => Ok(Declared::Length(n)),
        (true, None) => Err(Error::InvalidContentLength),
    }
}

fn decimal(s: &[u8]) -> Option<u64> {
    if s.is_empty() {
        return None;
    }
    s.iter().try_fold(0u64, |n, &d| {
        if !d.is_ascii_digit() {
            return None;
        }
        n.checked_mul(10)?.checked_add(u64::from(d - b'0'))
    })
}
