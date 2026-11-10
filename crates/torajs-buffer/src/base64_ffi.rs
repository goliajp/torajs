//! The kernels behind the injected `atob` / `btoa` globals (HTML
//! "forgiving-base64 decode" / "forgiving-base64 encode"). Both read a
//! string whose code units are all at most 0xFF as one byte each, the
//! way the two functions see their argument.
//!
//! Each direction is a validity test and a conversion: the function
//! around them throws the `InvalidCharacterError` DOMException, which
//! only the injected TypeScript can build. A program that calls only
//! `btoa` references neither decode kernel, so the decoder is not
//! linked into it.

use core::ffi::c_void;

use torajs_rc::str_wtf8::StrWtf8;

use crate::uint8array_codec::{LastChunk, decode_base64, encode_base64};

unsafe extern "C" {
    fn __torajs_str_alloc(bytes: *const u8, len: i64) -> *mut u8;
}

/// Every code unit of the WTF-8 text is at most 0xFF: U+0080..U+00FF
/// take the lead bytes 0xC2 / 0xC3, and every larger code unit
/// (surrogates included) a lead byte of 0xC4 or more.
fn is_latin1(wtf8: &[u8]) -> bool {
    wtf8.iter().all(|&b| b < 0xC4)
}

/// The code units of Latin-1 WTF-8 text, one byte each: a lead byte
/// 0xC2 / 0xC3 carries the top two bits, its continuation the rest.
fn latin1_bytes(wtf8: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(wtf8.len());
    let mut bytes = wtf8.iter().copied();
    while let Some(b) = bytes.next() {
        if b < 0x80 {
            out.push(b);
        } else {
            let tail = bytes.next().unwrap_or(0x80);
            out.push(((b & 0x1F) << 6) | (tail & 0x3F));
        }
    }
    out
}

/// The WTF-8 text whose code units are the bytes.
fn latin1_text(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() * 2);
    for &b in bytes {
        if b < 0x80 {
            out.push(b);
        } else {
            out.push(0xC0 | (b >> 6));
            out.push(0x80 | (b & 0x3F));
        }
    }
    out
}

/// btoa's input test: a code unit above 0xFF is an
/// `InvalidCharacterError`.
fn btoa_valid(wtf8: &[u8]) -> bool {
    is_latin1(wtf8)
}

/// forgiving-base64 encode of the text's code units; the text passed
/// [`btoa_valid`].
fn btoa(wtf8: &[u8]) -> Vec<u8> {
    encode_base64(&latin1_bytes(wtf8), false, false)
}

/// forgiving-base64 decode. After the ASCII whitespace is removed, at
/// most two trailing `=` of a length that is a multiple of four go,
/// and a length of 1 mod 4 or a character outside the alphabet fails.
/// That is the TC39 base64 decoder's loose last-chunk mode: a `=`
/// anywhere but the end of such a length is an error there too, and
/// both ignore the bits a short final chunk carries past its bytes.
fn atob(wtf8: &[u8]) -> Option<Vec<u8>> {
    let d = decode_base64(wtf8, false, LastChunk::Loose, usize::MAX);
    d.err.is_none().then_some(d.bytes)
}

/// Whether `btoa(s)` encodes rather than throws.
///
/// # Safety
/// `s` is a live Str cell (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_btoa_valid(s: *const c_void) -> bool {
    btoa_valid(unsafe { StrWtf8::of(s) }.as_bytes())
}

/// `btoa(s)` for an `s` that [`__torajs_btoa_valid`] accepted: an
/// owned Str.
///
/// # Safety
/// `s` is a live Str cell (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_btoa(s: *const c_void) -> *mut u8 {
    let text = btoa(unsafe { StrWtf8::of(s) }.as_bytes());
    unsafe { __torajs_str_alloc(text.as_ptr(), text.len() as i64) }
}

/// Whether `atob(s)` decodes rather than throws.
///
/// # Safety
/// `s` is a live Str cell (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_atob_valid(s: *const c_void) -> bool {
    atob(unsafe { StrWtf8::of(s) }.as_bytes()).is_some()
}

/// `atob(s)` for an `s` that [`__torajs_atob_valid`] accepted: an
/// owned Str, one code unit per decoded byte.
///
/// # Safety
/// `s` is a live Str cell (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_atob(s: *const c_void) -> *mut u8 {
    let bytes = atob(unsafe { StrWtf8::of(s) }.as_bytes()).unwrap_or_default();
    let text = latin1_text(&bytes);
    unsafe { __torajs_str_alloc(text.as_ptr(), text.len() as i64) }
}

#[cfg(test)]
mod tests {
    use super::{atob, btoa, btoa_valid, latin1_text};

    fn utf8(s: &str) -> &[u8] {
        s.as_bytes()
    }

    #[test]
    fn btoa_takes_code_units_up_to_0xff() {
        assert_eq!(btoa(utf8("")), b"");
        assert_eq!(btoa(utf8("null")), b"bnVsbA==");
        assert_eq!(btoa(utf8("ab")), b"YWI=");
        assert_eq!(btoa(utf8("\u{ff}\u{80}")), b"/4A=");
        assert!(btoa_valid(utf8("\u{ff}")));
        assert!(!btoa_valid(utf8("\u{100}")));
        assert!(!btoa_valid(utf8("\u{20ac}")));
        // a lone surrogate in WTF-8
        assert!(!btoa_valid(&[0xED, 0xA0, 0x80]));
    }

    #[test]
    fn atob_is_forgiving() {
        let ok = |s: &str| atob(utf8(s)).map(|b| latin1_text(&b));
        assert_eq!(ok(""), Some(b"".to_vec()));
        assert_eq!(ok("bnVsbA=="), Some(b"null".to_vec()));
        assert_eq!(ok("bnVsbA"), Some(b"null".to_vec()));
        assert_eq!(ok(" bn\tVs\nbA\x0c=\r= "), Some(b"null".to_vec()));
        assert_eq!(ok("YR=="), Some(b"a".to_vec()));
        assert_eq!(ok("/4A="), Some("\u{ff}\u{80}".as_bytes().to_vec()));
        for bad in [
            "a",
            "abcde",
            "ab=",
            "ab=c",
            "abc==",
            "a===",
            "====",
            "=",
            "ab\u{a0}",
            "ab*c",
            "undefined",
            "YQ==YQ==",
        ] {
            assert_eq!(ok(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn every_byte_round_trips() {
        let bytes: Vec<u8> = (0..=255).collect();
        let text = latin1_text(&bytes);
        let enc = btoa(&text);
        assert_eq!(atob(&enc), Some(bytes));
    }
}
