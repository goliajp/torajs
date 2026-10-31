//! JSON with comments and trailing commas, the dialect `tsconfig.json`
//! and `jsconfig.json` are written in.

use super::{JsonError, Value, parse};
use alloc::string::String;
use core::ops::Range;

/// Parse one JSON document that may also hold `//` and `/* */` comments,
/// a comma after the last element of an array or object and a leading
/// byte order mark, as TypeScript reads `tsconfig.json`.
///
/// The extensions are blanked to spaces before the strict reader runs,
/// so an error's [`offset`](JsonError::offset) still points into
/// `text`. [`parse`] itself stays strict.
///
/// ```
/// use torajs_resolve::json::parse_jsonc;
/// let v = parse_jsonc("{ // note\n \"a\": [1, 2,], /* x */ }").unwrap();
/// assert_eq!(v.as_object().unwrap().keys().collect::<Vec<_>>(), ["a"]);
/// ```
///
/// # Errors
///
/// What [`parse`] reports for the text once comments and trailing
/// commas are taken out; an unterminated `/*` comment is left in place
/// and fails there.
pub fn parse_jsonc(text: &str) -> Result<Value, JsonError> {
    let src = text.as_bytes();
    let mut blank: alloc::vec::Vec<Range<usize>> = alloc::vec::Vec::new();
    let bom = if text.starts_with('\u{FEFF}') { 3 } else { 0 };
    if bom > 0 {
        blank.push(0..bom);
    }
    // the last comma outside a string, until something other than
    // whitespace or a comment follows it
    let mut comma: Option<usize> = None;
    // the last byte outside whitespace and comments, `"` for a string;
    // only a comma after a value can be a trailing one
    let mut prev = b'[';
    let mut i = bom;
    while i < src.len() {
        match src[i] {
            b'"' => {
                comma = None;
                prev = b'"';
                i = string_end(src, i);
            }
            b'/' if src.get(i + 1) == Some(&b'/') => {
                let end = line_end(src, i);
                blank.push(i..end);
                i = end;
            }
            b'/' if src.get(i + 1) == Some(&b'*') => {
                let Some(n) = src[i + 2..].windows(2).position(|w| w == b"*/") else {
                    break;
                };
                let end = i + 2 + n + 2;
                blank.push(i..end);
                i = end;
            }
            b' ' | b'\t' | b'\n' | b'\r' => i += 1,
            b => {
                if let (Some(at), b'}' | b']') = (comma, b) {
                    blank.push(at..at + 1);
                }
                comma = (b == b',' && !matches!(prev, b'[' | b'{' | b',')).then_some(i);
                prev = b;
                i += 1;
            }
        }
    }
    if blank.is_empty() {
        return parse(text);
    }
    blank.sort_by_key(|r| r.start);
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for r in blank {
        // every range starts and ends next to an ASCII byte, the end of
        // the text or a whole U+FEFF / U+2028 / U+2029, so the slices
        // are on char boundaries
        out.push_str(&text[at..r.start]);
        out.extend(core::iter::repeat_n(' ', r.end - r.start));
        at = r.end;
    }
    out.push_str(&text[at..]);
    parse(&out)
}

/// Where the `//` comment at `start` ends: before a `\n` or `\r`, which
/// the strict reader takes as whitespace, or just past a U+2028 /
/// U+2029, which it does not (TypeScript ends a line at all four).
fn line_end(src: &[u8], start: usize) -> usize {
    let mut i = start;
    while i < src.len() {
        match src[i] {
            b'\n' | b'\r' => return i,
            0xE2 if src.get(i + 1) == Some(&0x80)
                && matches!(src.get(i + 2), Some(0xA8 | 0xA9)) =>
            {
                return i + 3;
            }
            _ => i += 1,
        }
    }
    src.len()
}

/// The index just past the string that opens at `start`, or the end of
/// the input when it never closes.
fn string_end(src: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    while i < src.len() {
        match src[i] {
            b'\\' => i += 2,
            b'"' => return i + 1,
            _ => i += 1,
        }
    }
    src.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::JsonErrorKind;
    use alloc::string::ToString;

    fn keys(text: &str) -> alloc::vec::Vec<String> {
        let v = parse_jsonc(text).unwrap();
        v.as_object()
            .unwrap()
            .keys()
            .map(|k| k.to_string())
            .collect()
    }

    #[test]
    fn byte_order_mark_and_line_ends() {
        assert_eq!(keys("\u{FEFF}{\"a\": 1}"), ["a"]);
        // a byte order mark anywhere else stays an error
        assert!(parse_jsonc("{\u{FEFF}\"a\": 1}").is_err());
        for end in ["\r", "\r\n", "\u{2028}", "\u{2029}"] {
            assert_eq!(
                keys(&alloc::format!("{{ // c{end} \"a\": 1}}")),
                ["a"],
                "{end:?}"
            );
        }
        let e = parse_jsonc("\u{FEFF}[1, x]").unwrap_err();
        assert_eq!(e.offset(), 7);
    }

    #[test]
    fn comments_and_trailing_commas() {
        assert_eq!(keys("{\"a\": 1, // x\n \"b\": [2,], /* y */ }"), ["a", "b"]);
        assert_eq!(keys("/* é */ {\"a\": [1, /* c */ ] , // é\n}"), ["a"]);
    }

    #[test]
    fn string_contents_are_kept() {
        let v = parse_jsonc(r#"{"a": "// not a comment ,]", "b\"/*": ",}"}"#).unwrap();
        let o = v.as_object().unwrap();
        assert_eq!(o.get("a").unwrap().as_str(), Some("// not a comment ,]"));
        assert_eq!(o.get("b\"/*").unwrap().as_str(), Some(",}"));
    }

    #[test]
    fn what_stays_an_error() {
        // a lone comma, a doubled comma and an unterminated comment
        for bad in ["[,]", "{ /* c */ ,}", "[1,,]", "{\"a\": 1 /* open"] {
            assert!(parse_jsonc(bad).is_err(), "{bad}");
        }
        // offsets still point into the original text
        let e = parse_jsonc("/* c */ [1, x]").unwrap_err();
        assert_eq!((e.kind(), e.offset()), (JsonErrorKind::UnexpectedByte, 12));
    }

    #[test]
    fn strict_parse_is_unchanged() {
        assert!(parse("[1,]").is_err());
        assert!(parse("[1] // c").is_err());
    }
}
