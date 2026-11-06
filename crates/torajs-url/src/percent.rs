//! Percent-encoding and percent-decoding (URL Standard §1.3).
//!
//! An [`EncodeSet`] names the ASCII code points to encode; every
//! non-ASCII code point is always encoded, as the UTF-8 bytes of the
//! code point.
//!
//! ```
//! use torajs_url::percent::{self, EncodeSet};
//!
//! let mut out = String::new();
//! percent::encode_str(&mut out, "a b/é", EncodeSet::COMPONENT);
//! assert_eq!(out, "a%20b%2F%C3%A9");
//! assert_eq!(percent::decode(out.as_bytes()), "a b/é".as_bytes());
//! ```

use alloc::string::String;
use alloc::vec::Vec;

/// A percent-encode set: the ASCII code points to percent-encode, on top
/// of every code point above U+007F.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EncodeSet(u128);

impl EncodeSet {
    /// The C0 control percent-encode set: U+0000 to U+001F and U+007F.
    pub const C0_CONTROL: EncodeSet = EncodeSet(((1 << 0x20) - 1) | (1 << 0x7f));
    /// The fragment percent-encode set.
    pub const FRAGMENT: EncodeSet = Self::C0_CONTROL.with(b" \"<>`");
    /// The query percent-encode set.
    pub const QUERY: EncodeSet = Self::C0_CONTROL.with(b" \"#<>");
    /// The special-query percent-encode set, used in special URLs.
    pub const SPECIAL_QUERY: EncodeSet = Self::QUERY.with(b"'");
    /// The path percent-encode set.
    pub const PATH: EncodeSet = Self::QUERY.with(b"?^`{}");
    /// The userinfo percent-encode set.
    pub const USERINFO: EncodeSet = Self::PATH.with(b"/:;=@[\\]^|");
    /// The component percent-encode set, as `encodeURIComponent` uses.
    pub const COMPONENT: EncodeSet = Self::USERINFO.with(b"$%&+,");
    /// The `application/x-www-form-urlencoded` percent-encode set.
    pub const FORM_URLENCODED: EncodeSet = Self::COMPONENT.with(b"!'()~");

    const fn with(self, ascii: &[u8]) -> EncodeSet {
        let mut bits = self.0;
        let mut i = 0;
        while i < ascii.len() {
            bits |= 1 << ascii[i];
            i += 1;
        }
        EncodeSet(bits)
    }

    /// Whether `c` is in the set.
    ///
    /// ```
    /// use torajs_url::percent::EncodeSet;
    ///
    /// assert!(EncodeSet::PATH.contains('?'));
    /// assert!(!EncodeSet::QUERY.contains('?'));
    /// assert!(EncodeSet::C0_CONTROL.contains('é'));
    /// ```
    pub const fn contains(self, c: char) -> bool {
        let cp = c as u32;
        cp >= 0x80 || self.0 & (1 << cp) != 0
    }
}

const HEX: &[u8; 16] = b"0123456789ABCDEF";

/// Appends `%XX` for `byte`, with uppercase hex digits.
fn push_byte(out: &mut String, byte: u8) {
    out.push('%');
    out.push(HEX[usize::from(byte >> 4)] as char);
    out.push(HEX[usize::from(byte & 0xf)] as char);
}

/// Appends `c`, UTF-8 percent-encoded if it is in `set`.
///
/// ```
/// use torajs_url::percent::{self, EncodeSet};
///
/// let mut out = String::new();
/// percent::encode_char(&mut out, ' ', EncodeSet::QUERY);
/// percent::encode_char(&mut out, '/', EncodeSet::QUERY);
/// percent::encode_char(&mut out, 'é', EncodeSet::QUERY);
/// assert_eq!(out, "%20/%C3%A9");
/// ```
pub fn encode_char(out: &mut String, c: char, set: EncodeSet) {
    if !set.contains(c) {
        out.push(c);
        return;
    }
    let mut buf = [0; 4];
    for &b in c.encode_utf8(&mut buf).as_bytes() {
        push_byte(out, b);
    }
}

/// Appends `input`, each code point in `set` UTF-8 percent-encoded.
///
/// ```
/// use torajs_url::percent::{self, EncodeSet};
///
/// let mut out = String::from("/");
/// percent::encode_str(&mut out, "a b?c", EncodeSet::PATH);
/// assert_eq!(out, "/a%20b%3Fc");
/// ```
pub fn encode_str(out: &mut String, input: &str, set: EncodeSet) {
    for c in input.chars() {
        encode_char(out, c, set);
    }
}

/// Percent-decodes `input`: each `%XX` with two hex digits becomes that
/// byte, and every other byte, including a `%` not followed by two hex
/// digits, is kept as it is.
///
/// ```
/// use torajs_url::percent;
///
/// assert_eq!(percent::decode(b"a%20b%zz%"), b"a b%zz%");
/// assert_eq!(percent::decode(b"%C3%A9"), "é".as_bytes());
/// ```
pub fn decode(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let b = input[i];
        if b == b'%'
            && let (Some(hi), Some(lo)) = (hex_digit(input.get(i + 1)), hex_digit(input.get(i + 2)))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(b);
        i += 1;
    }
    out
}

fn hex_digit(b: Option<&u8>) -> Option<u8> {
    let b = *b?;
    (b as char).to_digit(16).map(|d| d as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_nest() {
        for c in ['\0', '\x1f', '\x7f', 'é'] {
            assert!(EncodeSet::C0_CONTROL.contains(c));
        }
        assert!(!EncodeSet::C0_CONTROL.contains(' '));
        assert!(EncodeSet::PATH.contains('^') && !EncodeSet::QUERY.contains('^'));
        assert!(EncodeSet::SPECIAL_QUERY.contains('\'') && !EncodeSet::QUERY.contains('\''));
        assert!(EncodeSet::COMPONENT.contains('%') && !EncodeSet::USERINFO.contains('%'));
        assert!(!EncodeSet::FORM_URLENCODED.contains('*'));
    }

    #[test]
    fn decode_keeps_stray_percent() {
        assert_eq!(decode(b"%41%4g%%2"), b"A%4g%%2");
        assert_eq!(decode(b"%e2%80%a0"), "\u{2020}".as_bytes());
    }
}
