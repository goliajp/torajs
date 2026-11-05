//! A string argument as Node's `util.inspect` spells it, the
//! `Received …` part of an `ERR_INVALID_ARG_VALUE` message: quoted,
//! with control characters, the quote and backslash escaped, a lone
//! surrogate as `\uXXXX`, cut at 10000 code units with a `... N more
//! characters` trailer, and a string longer than 124 units split after
//! each newline into quoted pieces joined by ` +\n  `. The caller cuts the
//! result at 128 units, as the error's message does.

use core::ffi::c_void;

use crate::helpers::{str_alloc_with, str_view};

/// `util.inspect`'s `maxStringLength`.
const MAX_STRING_LENGTH: usize = 10000;
/// A string longer than this splits at its newlines (`breakLength`
/// 128, less the 4 columns `inspect` keeps free).
const SPLIT_ABOVE: usize = 124;

/// The escape `util.inspect` writes for `u`, a code unit below 0xA0, or
/// `None` when it stands for itself.
fn meta(u: u16, quote: u16) -> Option<String> {
    Some(match u {
        0x08 => "\\b".into(),
        0x09 => "\\t".into(),
        0x0A => "\\n".into(),
        0x0C => "\\f".into(),
        0x0D => "\\r".into(),
        0x00..=0x1F | 0x7F..=0x9F => format!("\\x{u:02X}"),
        0x5C => "\\\\".into(),
        0x27 if quote == 0x27 => "\\'".into(),
        _ => return None,
    })
}

/// Node's `strEscape`: the quote is `'` unless the string holds one;
/// then `"` when it holds none, else a backtick when it holds neither
/// one nor `${`, else `'` with every `'` escaped.
fn str_escape(units: &[u16], out: &mut String) {
    let has = |c: u8| units.contains(&(c as u16));
    let dollar_brace = units.windows(2).any(|w| w == [0x24, 0x7B]);
    let quote = match (has(b'\''), has(b'"'), has(b'`') || dollar_brace) {
        (false, ..) => b'\'',
        (true, false, _) => b'"',
        (true, true, false) => b'`',
        (true, true, true) => b'\'',
    } as u16;
    out.push(quote as u8 as char);
    let mut i = 0;
    while i < units.len() {
        let u = units[i];
        let pair = (0xD800..=0xDBFF).contains(&u)
            && units
                .get(i + 1)
                .is_some_and(|l| (0xDC00..=0xDFFF).contains(l));
        if pair {
            out.extend(char::decode_utf16([u, units[i + 1]]).map(|c| c.unwrap()));
            i += 2;
            continue;
        }
        match (u < 0xA0).then(|| meta(u, quote)).flatten() {
            Some(e) => out.push_str(&e),
            None if (0xD800..=0xDFFF).contains(&u) => out.push_str(&format!("\\u{u:x}")),
            None => out.push(char::from_u32(u as u32).unwrap()),
        }
        i += 1;
    }
    out.push(quote as u8 as char);
}

/// `util.inspect(s)` for the string whose code units are `units`.
fn inspect(units: &[u16]) -> String {
    let (units, rest) = match units.len().checked_sub(MAX_STRING_LENGTH) {
        Some(rest) if rest > 0 => (&units[..MAX_STRING_LENGTH], rest),
        _ => (units, 0),
    };
    let mut out = String::new();
    if units.len() > SPLIT_ABOVE {
        let mut pieces = units.split_inclusive(|&u| u == 0x0A).peekable();
        while let Some(line) = pieces.next() {
            str_escape(line, &mut out);
            if pieces.peek().is_some() {
                out.push_str(" +\n  ");
            }
        }
    } else {
        str_escape(units, &mut out);
    }
    if rest > 0 {
        let s = if rest > 1 { "s" } else { "" };
        out.push_str(&format!("... {rest} more character{s}"));
    }
    out
}

/// `util.inspect(s)` for the Str `s`, a fresh Str.
///
/// # Safety
/// `s` is a live `*const Str`; the Str allocator must be linked.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_fs_inspect_str(s: *const c_void) -> *mut c_void {
    let (payload, _, is_latin1) = unsafe { str_view(s as *const u8) };
    let units: Vec<u16> = match is_latin1 {
        true => payload.iter().map(|&b| b as u16).collect(),
        false => payload
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&p| u16::from_le_bytes(p))
            .collect(),
    };
    unsafe { str_alloc_with(inspect(&units).as_bytes()) as *mut c_void }
}

#[cfg(test)]
mod tests {
    use super::inspect;

    fn of(s: &str) -> String {
        inspect(&s.encode_utf16().collect::<Vec<_>>())
    }

    #[test]
    fn control_characters_backslash_and_the_quote_are_escaped() {
        assert_eq!(of("/tmp/x\0junk"), "'/tmp/x\\x00junk'");
        assert_eq!(
            of("a\tb\nc\x0b\x7f\u{9f}\u{a0}"),
            "'a\\tb\\nc\\x0B\\x7F\\x9F\u{a0}'"
        );
        assert_eq!(of("a\\b"), "'a\\\\b'");
    }

    #[test]
    fn the_quote_is_one_the_string_does_not_hold() {
        assert_eq!(of("it's"), "\"it's\"");
        assert_eq!(of("it's \"x\""), "`it's \"x\"`");
        assert_eq!(of("it's \"x\" `y`"), "'it\\'s \"x\" `y`'");
        assert_eq!(of("it's \"x\" ${y}"), "'it\\'s \"x\" ${y}'");
    }

    #[test]
    fn a_lone_surrogate_is_escaped_and_a_pair_is_kept() {
        let units = [0x61, 0xD83D, 0x62, 0xD83D, 0xDE00, 0xDC00];
        assert_eq!(inspect(&units), "'a\\ud83db\u{1F600}\\udc00'");
    }

    #[test]
    fn a_long_string_splits_after_its_newlines_and_a_huge_one_is_cut() {
        let line = "x".repeat(70);
        let two = format!("{line}\n{line}");
        assert_eq!(of(&two), format!("'{line}\\n' +\n  '{line}'"));
        assert_eq!(of(&format!("{line}\n")), format!("'{line}\\n'"));
        let huge = "y".repeat(10002);
        let want = format!("'{}'... 2 more characters", "y".repeat(10000));
        assert_eq!(of(&huge), want);
        assert!(of(&"y".repeat(10001)).ends_with("'... 1 more character"));
    }
}
