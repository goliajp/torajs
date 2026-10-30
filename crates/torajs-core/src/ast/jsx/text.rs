//! JSX text and attribute strings: HTML character references decoded
//! the way Babel's `jsxReadEntity` decodes them, and child text
//! collapsed the way React's JSX transform (Babel
//! `cleanJSXElementLiteralChild`) collapses it.

use super::entities::named_entity;
use torajs_wtf8::Wtf8Buf;

/// The value of JSX text (`text`) or of an attribute string's
/// contents: `&name;`, `&#123;` and `&#x7B;` decoded, anything else
/// starting with `&` kept as written. Text also reads a CRLF as one LF.
pub fn decode_jsx(raw: &str, text: bool) -> Wtf8Buf {
    let b = raw.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'&' => match read_entity(raw, i + 1) {
                Some((cp, next)) => {
                    torajs_wtf8::push_code_point(&mut out, cp);
                    i = next;
                }
                None => {
                    out.push(b'&');
                    i += 1;
                }
            },
            b'\r' if text && b.get(i + 1) == Some(&b'\n') => {
                out.push(b'\n');
                i += 2;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    Wtf8Buf::from_bytes(out).expect("decoded JSX text is WTF-8")
}

/// The reference starting right after an `&` at `start`: its code
/// point and the index past its `;`, or none when it is not one.
/// A numeric reference takes decimal digits or `x` and hex digits; a
/// name must end in `;` within ten characters.
fn read_entity(raw: &str, start: usize) -> Option<(u32, usize)> {
    let b = raw.as_bytes();
    if b.get(start) == Some(&b'#') {
        let mut p = start + 1;
        let radix = if b.get(p) == Some(&b'x') {
            p += 1;
            16
        } else {
            10
        };
        let digits = p;
        let mut v: u32 = 0;
        while let Some(d) = b.get(p).and_then(|&c| (c as char).to_digit(radix)) {
            v = v.saturating_mul(radix).saturating_add(d);
            p += 1;
        }
        let ok = p > digits && b.get(p) == Some(&b';') && v <= 0x10FFFF;
        return ok.then_some((v, p + 1));
    }
    let mut p = start;
    while p < b.len() && p - start < 10 {
        if b[p] == b';' {
            return named_entity(&raw[start..p]).map(|cp| (cp, p + 1));
        }
        p += 1;
    }
    None
}

/// Decoded JSX child text as the element's child string: lines split
/// at line terminators, tabs read as spaces, the spaces next to a line
/// break dropped, and the surviving lines joined by one space. Text
/// that collapses to nothing is no child at all.
pub fn clean_jsx_text(value: &Wtf8Buf) -> Option<Wtf8Buf> {
    let lines = split_lines(value.as_bytes());
    let last_non_empty = lines
        .iter()
        .rposition(|l| l.iter().any(|&c| c != b' ' && c != b'\t'))
        .unwrap_or(0);
    let mut out: Vec<u8> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let mut s = 0;
        let mut e = line.len();
        if i != 0 {
            while s < e && matches!(line[s], b' ' | b'\t') {
                s += 1;
            }
        }
        if i != lines.len() - 1 {
            while e > s && matches!(line[e - 1], b' ' | b'\t') {
                e -= 1;
            }
        }
        if s == e {
            continue;
        }
        out.extend(
            line[s..e]
                .iter()
                .map(|&c| if c == b'\t' { b' ' } else { c }),
        );
        if i != last_non_empty {
            out.push(b' ');
        }
    }
    (!out.is_empty()).then(|| Wtf8Buf::from_bytes(out).expect("cleaned JSX text is WTF-8"))
}

/// Splits at `\r\n`, `\n` or `\r`.
fn split_lines(b: &[u8]) -> Vec<&[u8]> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\r' | b'\n' => {
                lines.push(&b[start..i]);
                i += if b[i] == b'\r' && b.get(i + 1) == Some(&b'\n') {
                    2
                } else {
                    1
                };
                start = i;
            }
            _ => i += 1,
        }
    }
    lines.push(&b[start..]);
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dec(raw: &str, text: bool) -> String {
        decode_jsx(raw, text).to_string_lossy_owned()
    }

    fn clean(raw: &str) -> Option<String> {
        clean_jsx_text(&decode_jsx(raw, true)).map(|w| w.to_string_lossy_owned())
    }

    #[test]
    fn named_references_decode() {
        assert_eq!(dec("a &amp; b", true), "a & b");
        assert_eq!(dec("&lt;&gt;&quot;&apos;", false), "<>\"'");
        assert_eq!(
            dec("&nbsp;&copy;&hellip;&thetasym;", true),
            "\u{A0}\u{A9}\u{2026}\u{3D1}"
        );
        assert_eq!(
            dec("&AElig;&aelig;&Dagger;&dagger;", true),
            "\u{C6}\u{E6}\u{2021}\u{2020}"
        );
        assert_eq!(dec("&lang;&rang;", true), "\u{2329}\u{232A}");
    }

    #[test]
    fn numeric_references_decode() {
        assert_eq!(dec("&#123;&#x7B;&#x7b;", true), "{{{");
        assert_eq!(dec("&#128512;&#x1F600;", false), "\u{1F600}\u{1F600}");
        assert_eq!(dec("&#0;", true), "\0");
        // two references spelling a surrogate pair are one code point
        assert_eq!(dec("&#xD83D;&#xDE00;", true), "\u{1F600}");
        assert!(decode_jsx("&#xD83D;", true).has_lone_surrogates());
    }

    #[test]
    fn invalid_references_stay_as_written() {
        for raw in [
            "&",
            "a & b",
            "&amp",
            "&#;",
            "&#x;",
            "&#X41;",
            "&#12a;",
            "&#x110000;",
            "&#99999999999;",
            "&nosuch;",
            "&abcdefghij;",
            "&;",
            "&#x41",
            "&AMP;",
        ] {
            assert_eq!(dec(raw, true), raw, "{raw}");
        }
        // the name scan stops after ten characters, the rest is text
        assert_eq!(dec("&amp;&abcdefghijk;&lt;", true), "&&abcdefghijk;<");
        assert_eq!(dec("&&amp;", true), "&&");
    }

    #[test]
    fn crlf_reads_as_lf_in_text_only() {
        assert_eq!(dec("a\r\nb\rc", true), "a\nb\rc");
        assert_eq!(dec("a\r\nb", false), "a\r\nb");
    }

    #[test]
    fn whitespace_collapses_like_react() {
        assert_eq!(clean("hello"), Some("hello".into()));
        assert_eq!(clean("  a  b  "), Some("  a  b  ".into()));
        assert_eq!(
            clean("\n    hello\n    world\n  "),
            Some("hello world".into())
        );
        assert_eq!(clean("a \n  b"), Some("a b".into()));
        assert_eq!(clean("\n   \n\t\n"), None);
        assert_eq!(clean(""), None);
        assert_eq!(clean("x\t\ty"), Some("x  y".into()));
        assert_eq!(clean("  lead\n"), Some("  lead".into()));
        assert_eq!(clean("\n  trail  "), Some("trail  ".into()));
        assert_eq!(clean("a\r\n  b\r  c"), Some("a b c".into()));
        // a decoded non-breaking space is not white space here
        assert_eq!(clean("\n  &nbsp;\n"), Some("\u{A0}".into()));
        // a decoded tab is
        assert_eq!(clean("a&#9;\n b"), Some("a b".into()));
    }
}
