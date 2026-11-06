//! The host parser and host serializer (URL Standard §3.5, §3.6).
//!
//! A parsed host is kept as its serialization: a domain, an IPv4
//! address in dotted decimal, an IPv6 address in brackets, an opaque
//! host or the empty host.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write;

use crate::ParseError;
use crate::percent::{self, EncodeSet};

/// Parses `input` as a host and returns its serialization; `opaque` is
/// set for a URL that is not special.
pub(crate) fn parse(input: &str, opaque: bool) -> Result<String, ParseError> {
    if let Some(rest) = input.strip_prefix('[') {
        let inner = rest.strip_suffix(']').ok_or(ParseError::InvalidIpv6)?;
        let pieces = parse_ipv6(inner.as_bytes())?;
        let mut out = String::from("[");
        write_ipv6(&mut out, &pieces);
        out.push(']');
        return Ok(out);
    }
    if opaque {
        return parse_opaque(input);
    }
    let domain = domain_to_ascii(percent::decode(input.as_bytes()))?;
    if ends_in_number(&domain) {
        let addr = parse_ipv4(&domain)?;
        let [a, b, c, d] = addr.to_be_bytes();
        let mut out = String::new();
        let _ = write!(out, "{a}.{b}.{c}.{d}");
        return Ok(out);
    }
    Ok(domain)
}

/// UTF-8 decoding, domain to ASCII with `beStrict` false, and the
/// forbidden domain code point check, on the percent-decoded host.
///
/// Domain to ASCII is ASCII lowercasing for an ASCII domain with no label
/// starting with `xn--`; anything else needs UTS #46 processing, which is
/// reported as [`ParseError::IdnaUnsupported`]. Two failures are found
/// first because UTS #46 cannot change them. Its mapping keeps every ASCII
/// code point (lowercasing letters), and NFC composes an ASCII code point
/// only as the first of a pair, with a non-ASCII mark after it; of the
/// forbidden domain code points only `<` and `>` compose (with U+0338,
/// into U+226E and U+226F). So a forbidden one that is not `<` or `>`
/// before a non-ASCII byte stays to fail the check after domain to ASCII.
/// And bytes that are not UTF-8 decode to U+FFFD, which UTS #46 disallows.
fn domain_to_ascii(bytes: Vec<u8>) -> Result<String, ParseError> {
    let stays =
        |i: usize, b: u8| !matches!(b, b'<' | b'>') || bytes.get(i + 1).is_none_or(u8::is_ascii);
    if bytes
        .iter()
        .enumerate()
        .any(|(i, &b)| b.is_ascii() && is_forbidden_domain(char::from(b)) && stays(i, b))
    {
        return Err(ParseError::ForbiddenHostCodePoint);
    }
    let Ok(mut domain) = String::from_utf8(bytes) else {
        return Err(ParseError::InvalidDomain);
    };
    if !domain.is_ascii() {
        return Err(ParseError::IdnaUnsupported);
    }
    domain.make_ascii_lowercase();
    if domain.split('.').any(|label| label.starts_with("xn--")) {
        return Err(ParseError::IdnaUnsupported);
    }
    if domain.is_empty() {
        return Err(ParseError::InvalidDomain);
    }
    Ok(domain)
}

fn is_forbidden_host(c: char) -> bool {
    matches!(
        c,
        '\0' | '\t'
            | '\n'
            | '\r'
            | ' '
            | '#'
            | '/'
            | ':'
            | '<'
            | '>'
            | '?'
            | '@'
            | '['
            | '\\'
            | ']'
            | '^'
            | '|'
    )
}

fn is_forbidden_domain(c: char) -> bool {
    is_forbidden_host(c) || c <= '\x1f' || c == '%' || c == '\x7f'
}

fn parse_opaque(input: &str) -> Result<String, ParseError> {
    if input.chars().any(is_forbidden_host) {
        return Err(ParseError::ForbiddenHostCodePoint);
    }
    let mut out = String::with_capacity(input.len());
    percent::encode_str(&mut out, input, EncodeSet::C0_CONTROL);
    Ok(out)
}

fn ends_in_number(domain: &str) -> bool {
    if domain.is_empty() {
        return false;
    }
    // a trailing empty label is dropped
    let domain = domain.strip_suffix('.').unwrap_or(domain);
    let last = domain.rsplit('.').next().unwrap_or_default();
    if !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()) {
        return true;
    }
    parse_ipv4_number(last).is_some()
}

/// The IPv4 number parser; values past `u32::MAX` saturate, which every
/// caller rejects anyway.
fn parse_ipv4_number(input: &str) -> Option<u64> {
    if input.is_empty() {
        return None;
    }
    let (digits, radix) = if let Some(hex) = input.strip_prefix("0x").or(input.strip_prefix("0X")) {
        (hex, 16)
    } else if input.len() >= 2
        && let Some(oct) = input.strip_prefix('0')
    {
        (oct, 8)
    } else {
        (input, 10)
    };
    let mut value: u64 = 0;
    for c in digits.chars() {
        let d = c.to_digit(radix)?;
        value = value
            .saturating_mul(u64::from(radix))
            .saturating_add(u64::from(d));
    }
    Some(value)
}

/// The IPv4 parser, for a domain that ends in a number.
fn parse_ipv4(input: &str) -> Result<u32, ParseError> {
    const ERR: ParseError = ParseError::InvalidIpv4;
    // a trailing empty part is dropped, unless it is the only part
    let input = input.strip_suffix('.').unwrap_or(input);
    let mut parts = input.split('.');
    // every part but the last is one byte, from the most significant
    let mut last = parts.next().and_then(parse_ipv4_number).ok_or(ERR)?;
    let mut addr: u64 = 0;
    let mut bytes = 0;
    for part in parts {
        if bytes == 3 || last > 255 {
            return Err(ERR);
        }
        addr += last << (8 * (3 - bytes));
        bytes += 1;
        last = parse_ipv4_number(part).ok_or(ERR)?;
    }
    // the last part fills the 4 - `bytes` bytes left
    if last >= 1 << (8 * (4 - bytes)) {
        return Err(ERR);
    }
    Ok((addr + last) as u32)
}

fn hex_value(b: u8) -> Option<u16> {
    (b as char).to_digit(16).map(|d| d as u16)
}

/// The IPv6 parser, on the text between the brackets.
fn parse_ipv6(input: &[u8]) -> Result<[u16; 8], ParseError> {
    const ERR: Result<[u16; 8], ParseError> = Err(ParseError::InvalidIpv6);
    let at = |i: usize| input.get(i).copied();
    let mut address = [0u16; 8];
    let mut piece = 0;
    let mut compress = None;
    let mut p = 0;
    if at(0) == Some(b':') {
        if at(1) != Some(b':') {
            return ERR;
        }
        p = 2;
        piece = 1;
        compress = Some(1);
    }
    while let Some(c) = at(p) {
        if piece == 8 {
            return ERR;
        }
        if c == b':' {
            if compress.is_some() {
                return ERR;
            }
            p += 1;
            piece += 1;
            compress = Some(piece);
            continue;
        }
        let mut value = 0u16;
        let mut length = 0;
        while length < 4
            && let Some(d) = at(p).and_then(hex_value)
        {
            value = value * 16 + d;
            p += 1;
            length += 1;
        }
        match at(p) {
            Some(b'.') => {
                if length == 0 || piece > 6 {
                    return ERR;
                }
                p -= length;
                piece = parse_embedded_ipv4(input, p, &mut address, piece)
                    .ok_or(ParseError::InvalidIpv6)?;
                break;
            }
            Some(b':') => {
                p += 1;
                if at(p).is_none() {
                    return ERR;
                }
            }
            Some(_) => return ERR,
            None => {}
        }
        address[piece] = value;
        piece += 1;
    }
    if let Some(compress) = compress {
        let mut swaps = piece - compress;
        piece = 7;
        while piece != 0 && swaps > 0 {
            address.swap(piece, compress + swaps - 1);
            piece -= 1;
            swaps -= 1;
        }
    } else if piece != 8 {
        return ERR;
    }
    Ok(address)
}

/// The dotted-decimal tail of an IPv6 address, from `p` to the end of
/// `input`, filling two pieces; returns the next piece index.
fn parse_embedded_ipv4(
    input: &[u8],
    mut p: usize,
    address: &mut [u16; 8],
    mut piece: usize,
) -> Option<usize> {
    let digit = |i: usize| {
        input
            .get(i)
            .filter(|b| b.is_ascii_digit())
            .map(|b| u16::from(b - b'0'))
    };
    let mut seen = 0;
    while p < input.len() {
        if seen > 0 {
            if input[p] == b'.' && seen < 4 {
                p += 1;
            } else {
                return None;
            }
        }
        let mut part = digit(p)?;
        p += 1;
        while let Some(d) = digit(p) {
            if part == 0 {
                return None;
            }
            part = part * 10 + d;
            if part > 255 {
                return None;
            }
            p += 1;
        }
        address[piece] = address[piece] * 0x100 + part;
        seen += 1;
        if seen == 2 || seen == 4 {
            piece += 1;
        }
    }
    (seen == 4).then_some(piece)
}

/// The IPv6 serializer, without the brackets: the first longest run of
/// two or more zero pieces becomes `::`.
fn write_ipv6(out: &mut String, pieces: &[u16; 8]) {
    let mut compress = None;
    let mut best = 1;
    let mut i = 0;
    while i < 8 {
        let start = i;
        while i < 8 && pieces[i] == 0 {
            i += 1;
        }
        if i - start > best {
            best = i - start;
            compress = Some(start);
        }
        i += 1;
    }
    let mut i = 0;
    while i < 8 {
        if compress == Some(i) {
            out.push_str(if i == 0 { "::" } else { ":" });
            i += best;
            continue;
        }
        let _ = write!(out, "{:x}", pieces[i]);
        if i != 7 {
            out.push(':');
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(s: &str) -> Result<String, ParseError> {
        parse(s, false)
    }

    #[test]
    fn ipv4_forms() {
        assert_eq!(host("0x7f.1").unwrap(), "127.0.0.1");
        assert_eq!(host("0300.0250.0.1").unwrap(), "192.168.0.1");
        assert_eq!(host("4294967295").unwrap(), "255.255.255.255");
        assert_eq!(host("1.2.3.4.").unwrap(), "1.2.3.4");
        assert_eq!(host("0x").unwrap(), "0.0.0.0");
        assert_eq!(host("1.65535").unwrap(), "1.0.255.255");
        assert_eq!(host("4294967296"), Err(ParseError::InvalidIpv4));
        assert_eq!(host("1.2.3.256"), Err(ParseError::InvalidIpv4));
        assert_eq!(host("256.1"), Err(ParseError::InvalidIpv4));
        assert_eq!(host("1.2.3.4.5"), Err(ParseError::InvalidIpv4));
        assert_eq!(host("09"), Err(ParseError::InvalidIpv4));
        assert_eq!(
            host("99999999999999999999999"),
            Err(ParseError::InvalidIpv4)
        );
        // the last label is not a number, so this stays a domain
        assert_eq!(host("1.2.3.x").unwrap(), "1.2.3.x");
    }

    #[test]
    fn ipv6_forms() {
        assert_eq!(host("[::]").unwrap(), "[::]");
        assert_eq!(host("[0:0:0:0:0:0:0:1]").unwrap(), "[::1]");
        assert_eq!(host("[1:0:0:2:0:0:0:3]").unwrap(), "[1:0:0:2::3]");
        assert_eq!(host("[1:0:2:0:3:0:4:0]").unwrap(), "[1:0:2:0:3:0:4:0]");
        assert_eq!(host("[::ffff:192.168.0.1]").unwrap(), "[::ffff:c0a8:1]");
        assert_eq!(host("[ABCD::]").unwrap(), "[abcd::]");
        assert_eq!(host("[1:2:3:4:5:6:7:8]").unwrap(), "[1:2:3:4:5:6:7:8]");
        for bad in [
            "[1:2:3:4:5:6:7:8:9]",
            "[1::2::3]",
            "[:1]",
            "[1:]",
            "[::1.2.3]",
            "[::1.2.3.04]",
            "[::1.2.3.256]",
            "[1:2:3:4:5:6:7:1.2.3.4]",
            "[12345::]",
            "[::1",
        ] {
            assert_eq!(host(bad), Err(ParseError::InvalidIpv6), "{bad}");
        }
    }

    #[test]
    fn domains_and_opaque_hosts() {
        assert_eq!(host("ExAmPle.%43om").unwrap(), "example.com");
        assert_eq!(host("a%25b"), Err(ParseError::ForbiddenHostCodePoint));
        assert_eq!(host("XN--zca"), Err(ParseError::IdnaUnsupported));
        assert_eq!(host("%C3%9F"), Err(ParseError::IdnaUnsupported));
        assert_eq!(host("%ff"), Err(ParseError::InvalidDomain));
        // decided before IDNA: UTS #46 keeps ASCII and disallows U+FFFD
        assert_eq!(host("ü<"), Err(ParseError::ForbiddenHostCodePoint));
        assert_eq!(host("ü%3C"), Err(ParseError::ForbiddenHostCodePoint));
        assert_eq!(host("xn--a%25"), Err(ParseError::ForbiddenHostCodePoint));
        assert_eq!(host("ü%ff"), Err(ParseError::InvalidDomain));
        // `<` and U+0338 compose into U+226E under NFC, so this is undecided
        assert_eq!(host("<\u{338}"), Err(ParseError::IdnaUnsupported));
        assert_eq!(host("%3C%CC%B8"), Err(ParseError::IdnaUnsupported));
        assert_eq!(host("<a\u{338}"), Err(ParseError::ForbiddenHostCodePoint));
        assert_eq!(parse("a b", true), Err(ParseError::ForbiddenHostCodePoint));
        assert_eq!(parse("A%zz\u{1}é", true).unwrap(), "A%zz%01%C3%A9");
    }
}
