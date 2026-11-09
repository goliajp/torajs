//! Splitting a head into CRLF-terminated lines and parsing the start
//! line and field lines (RFC 9112 §2 to §5).

use alloc::string::String;
use alloc::vec::Vec;

use crate::syntax::{is_field_byte, is_ows, is_target, is_token, trim_ows};
use crate::{Error, Header, Headers, Limits, Version};

/// A head split into its parsed start line and field lines.
pub(crate) struct RawHead<S> {
    pub(crate) start: S,
    pub(crate) headers: Headers,
    /// The bytes the head took, its empty line included.
    pub(crate) consumed: usize,
}

/// The start line as `start_line` parses it, the field lines and the
/// bytes taken, or `None` when `buf` ends before the empty line. The start
/// line is checked as soon as it is complete, before any field line.
pub(crate) fn parse_head<S>(
    buf: &[u8],
    limits: &Limits,
    skip_empty: bool,
    start_line: impl FnOnce(&[u8]) -> Result<S, Error>,
) -> Result<Option<RawHead<S>>, Error> {
    let mut lines = Lines {
        buf,
        pos: 0,
        max: limits.max_head_len,
    };
    let start = loop {
        match lines.next()? {
            None => return Ok(None),
            Some([]) if skip_empty => continue,
            Some(line) => break start_line(line)?,
        }
    };
    let mut headers = Headers::default();
    loop {
        let Some(line) = lines.next()? else {
            return Ok(None);
        };
        if line.is_empty() {
            return Ok(Some(RawHead {
                start,
                headers,
                consumed: lines.pos,
            }));
        }
        headers.entries.push(field_line(line)?);
    }
}

struct Lines<'a> {
    buf: &'a [u8],
    pos: usize,
    max: usize,
}

impl<'a> Lines<'a> {
    /// The next CRLF-terminated line without its CRLF.
    fn next(&mut self) -> Result<Option<&'a [u8]>, Error> {
        let rest = &self.buf[self.pos..];
        let Some(lf) = rest.iter().position(|&b| b == b'\n') else {
            return if self.buf.len() > self.max {
                Err(Error::HeadTooLarge)
            } else {
                Ok(None)
            };
        };
        if self.pos + lf + 1 > self.max {
            return Err(Error::HeadTooLarge);
        }
        let line = match rest[..lf].split_last() {
            Some((b'\r', line)) if !line.contains(&b'\r') => line,
            _ => return Err(Error::InvalidLineEnding),
        };
        self.pos += lf + 1;
        Ok(Some(line))
    }
}

/// `method SP request-target SP HTTP-version` (RFC 9112 §3).
pub(crate) fn request_line(line: &[u8]) -> Result<(String, String, Version), Error> {
    let mut parts = line.splitn(3, |&b| b == b' ');
    let (Some(method), Some(target), Some(version)) = (parts.next(), parts.next(), parts.next())
    else {
        return Err(Error::InvalidRequestLine);
    };
    if !is_token(method) {
        return Err(Error::InvalidMethod);
    }
    if !is_target(target) {
        return Err(Error::InvalidTarget);
    }
    Ok((ascii(method), ascii(target), parse_version(version)?))
}

/// `HTTP-version SP status-code SP [reason-phrase]` (RFC 9112 §4); the
/// space before an empty reason may be missing.
pub(crate) fn status_line(line: &[u8]) -> Result<(Version, u16, Vec<u8>), Error> {
    let version = parse_version(line.get(..8).ok_or(Error::InvalidStatusLine)?)?;
    if line.len() < 12 || line[8] != b' ' {
        return Err(Error::InvalidStatusLine);
    }
    let code = &line[9..12];
    if !code.iter().all(u8::is_ascii_digit) || code[0] == b'0' {
        return Err(Error::InvalidStatusLine);
    }
    let status = code.iter().fold(0u16, |n, d| n * 10 + u16::from(d - b'0'));
    let reason = match &line[12..] {
        [] => &[][..],
        [b' ', rest @ ..] if rest.iter().all(|&b| is_field_byte(b)) => rest,
        _ => return Err(Error::InvalidStatusLine),
    };
    Ok((version, status, reason.to_vec()))
}

fn field_line(line: &[u8]) -> Result<Header, Error> {
    if is_ows(line[0]) {
        return Err(Error::ObsoleteLineFolding);
    }
    let colon = line
        .iter()
        .position(|&b| b == b':')
        .ok_or(Error::InvalidHeaderName)?;
    let name = &line[..colon];
    if !is_token(name) {
        return Err(Error::InvalidHeaderName);
    }
    let value = trim_ows(&line[colon + 1..]);
    if !value.iter().all(|&b| is_field_byte(b)) {
        return Err(Error::InvalidHeaderValue);
    }
    Ok(Header {
        name: ascii(name),
        value: value.to_vec(),
    })
}

fn parse_version(v: &[u8]) -> Result<Version, Error> {
    match v {
        b"HTTP/1.1" => Ok(Version::Http11),
        b"HTTP/1.0" => Ok(Version::Http10),
        // a higher minor version is processed as the highest one
        // implemented (RFC 9110 §2.5)
        [b'H', b'T', b'T', b'P', b'/', b'1', b'.', minor] if minor.is_ascii_digit() => {
            Ok(Version::Http11)
        }
        [b'H', b'T', b'T', b'P', b'/', major, b'.', minor]
            if major.is_ascii_digit() && minor.is_ascii_digit() =>
        {
            Err(Error::UnsupportedVersion)
        }
        _ => Err(Error::InvalidVersion),
    }
}

/// Bytes already checked to be ASCII, as a `String`.
fn ascii(s: &[u8]) -> String {
    s.iter().map(|&b| char::from(b)).collect()
}
