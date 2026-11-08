//! `application/x-www-form-urlencoded` parsing and serializing (URL
//! Standard §5), the format of a query string as `URLSearchParams`
//! reads it.
//!
//! ```
//! use torajs_url::form;
//!
//! let pairs = form::parse(b"a=1&b=x+y&c");
//! assert_eq!(form::serialize(&pairs), "a=1&b=x+y&c=");
//! ```

use alloc::string::String;
use alloc::vec::Vec;
use core::borrow::Borrow;

use crate::percent::{self, EncodeSet};

/// Parses `input` into name-value pairs. Byte sequences that are not
/// UTF-8 after percent-decoding decode with U+FFFD replacement
/// characters, and a leading byte order mark is kept.
///
/// ```
/// use torajs_url::form;
///
/// let pairs = form::parse(b"a=1&&b=x+y%21&c");
/// let names: Vec<&str> = pairs.iter().map(|(n, _)| n.as_str()).collect();
/// assert_eq!(names, ["a", "b", "c"]);
/// assert_eq!(pairs[1].1, "x y!");
/// assert_eq!(pairs[2].1, "");
/// ```
pub fn parse(input: &[u8]) -> Vec<(String, String)> {
    input
        .split(|&b| b == b'&')
        .filter(|seq| !seq.is_empty())
        .map(|seq| {
            let (name, value) = match seq.iter().position(|&b| b == b'=') {
                Some(i) => (&seq[..i], &seq[i + 1..]),
                None => (seq, &seq[seq.len()..]),
            };
            (decode(name), decode(value))
        })
        .collect()
}

/// Decodes one name or value: `+` as a space, then percent-decoded,
/// with U+FFFD for byte sequences that are not UTF-8.
///
/// ```
/// use torajs_url::form;
///
/// assert_eq!(form::decode(b"a+b%21%FF"), "a b!\u{fffd}");
/// ```
pub fn decode(bytes: &[u8]) -> String {
    let plus_as_space: Vec<u8> = bytes
        .iter()
        .map(|&b| if b == b'+' { b' ' } else { b })
        .collect();
    String::from_utf8_lossy(&percent::decode(&plus_as_space)).into_owned()
}

/// Serializes name-value pairs, `name=value` joined by `&`, with spaces
/// as `+`.
///
/// Takes pairs by value or by reference, of anything that is `str`-like:
/// `[(&str, &str)]`, `Vec<(String, String)>`, `&Vec<(String, String)>`.
///
/// ```
/// use torajs_url::form;
///
/// assert_eq!(form::serialize([("q", "a b"), ("x", "1&2")]), "q=a+b&x=1%262");
/// let owned = vec![(String::from("é"), String::from("~"))];
/// assert_eq!(form::serialize(&owned), "%C3%A9=%7E");
/// ```
pub fn serialize<I, P, N, V>(pairs: I) -> String
where
    I: IntoIterator<Item = P>,
    P: Borrow<(N, V)>,
    N: AsRef<str>,
    V: AsRef<str>,
{
    let mut out = String::new();
    for (i, pair) in pairs.into_iter().enumerate() {
        if i > 0 {
            out.push('&');
        }
        let (name, value) = pair.borrow();
        encode(&mut out, name.as_ref());
        out.push('=');
        encode(&mut out, value.as_ref());
    }
    out
}

/// Appends one name or value to `out`, encoded as [`serialize`]
/// encodes it.
///
/// ```
/// use torajs_url::form;
///
/// let mut out = String::new();
/// form::encode(&mut out, "a b&é");
/// assert_eq!(out, "a+b%26%C3%A9");
/// ```
pub fn encode(out: &mut String, s: &str) {
    for c in s.chars() {
        if c == ' ' {
            out.push('+');
        } else {
            percent::encode_char(out, c, EncodeSet::FORM_URLENCODED);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|&(n, v)| (n.into(), v.into())).collect()
    }

    #[test]
    fn parse_splits_and_decodes() {
        assert!(parse(b"").is_empty());
        assert_eq!(
            parse(b"&&a&=&b=c=d"),
            pairs(&[("a", ""), ("", ""), ("b", "c=d")])
        );
        assert_eq!(parse(b"%20+%2B=%e2%80%a0"), pairs(&[("  +", "\u{2020}")]));
        assert_eq!(
            parse(b"x=%FF&%zz=1"),
            pairs(&[("x", "\u{fffd}"), ("%zz", "1")])
        );
        assert_eq!(
            parse("\u{feff}a=b".as_bytes()),
            pairs(&[("\u{feff}a", "b")])
        );
    }

    #[test]
    fn serialize_encodes() {
        let p = pairs(&[("a b", "c+d&e=f"), ("é", "*-._~!'()")]);
        let s = serialize(&p);
        assert_eq!(s, "a+b=c%2Bd%26e%3Df&%C3%A9=*-._%7E%21%27%28%29");
        assert_eq!(serialize(p), s);
    }

    #[test]
    fn round_trip() {
        let p = pairs(&[
            ("", ""),
            ("k", "v w"),
            ("%", "+"),
            ("\u{1f600}", "\u{0}\u{7f}"),
            ("a", "b=c&d"),
        ]);
        let s = serialize(&p);
        assert_eq!(parse(s.as_bytes()), p);
    }
}
