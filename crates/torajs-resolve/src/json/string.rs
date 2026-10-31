//! JSON string values, which may hold unpaired surrogates.

use alloc::borrow::Cow;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

/// A JSON string value as `JSON.parse` reads it: a sequence of UTF-16
/// code units, so `"\ud800"` is a one-unit string holding an unpaired
/// surrogate.
///
/// Stored as WTF-8: UTF-8 extended so that a surrogate code point takes
/// its three-byte form, with a surrogate pair always joined into one
/// four-byte character. A string without unpaired surrogates is plain
/// UTF-8, and byte equality is code-unit equality. Ordering is by those
/// bytes, which is not UTF-16 code-unit order: characters from U+E000 up
/// sort after supplementary-plane characters in UTF-16 but before them
/// here.
///
/// ```
/// use torajs_resolve::json::{parse, Value};
/// let v = parse(r#""a\ud800""#).unwrap();
/// let Value::String(s) = &v else { panic!() };
/// assert_eq!(s.as_str(), None);
/// assert_eq!(s.as_wtf8_bytes(), b"a\xed\xa0\x80");
/// assert_eq!(s.to_string_lossy(), "a\u{fffd}");
/// ```
#[derive(Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JsonString {
    bytes: Vec<u8>,
}

impl JsonString {
    /// The string, if it holds no unpaired surrogate.
    pub fn as_str(&self) -> Option<&str> {
        core::str::from_utf8(&self.bytes).ok()
    }

    /// The WTF-8 bytes.
    pub fn as_wtf8_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The WTF-8 bytes, owned.
    pub fn into_wtf8_bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// The string with each unpaired surrogate replaced by U+FFFD, as a
    /// `USVString` conversion reads it.
    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        if let Some(s) = self.as_str() {
            return Cow::Borrowed(s);
        }
        let mut out = String::with_capacity(self.bytes.len());
        // the only ill-formed sequences are surrogates, `ED A0..BF xx`,
        // which a UTF-8 decoder rejects one byte at a time
        for chunk in self.bytes.utf8_chunks() {
            out.push_str(chunk.valid());
            if chunk.invalid().first() == Some(&0xED) {
                out.push('\u{FFFD}');
            }
        }
        Cow::Owned(out)
    }

    pub(super) fn push_str(&mut self, s: &str) {
        self.bytes.extend_from_slice(s.as_bytes());
    }

    /// Append one code point; a surrogate takes the three-byte form.
    /// The caller joins pairs before pushing.
    pub(super) fn push_code_point(&mut self, cp: u32) {
        match char::from_u32(cp) {
            Some(c) => self.push_str(c.encode_utf8(&mut [0; 4])),
            None => self.bytes.extend_from_slice(&[
                0xE0 | (cp >> 12) as u8,
                0x80 | ((cp >> 6) & 0x3F) as u8,
                0x80 | (cp & 0x3F) as u8,
            ]),
        }
    }
}

impl From<&str> for JsonString {
    fn from(s: &str) -> Self {
        JsonString {
            bytes: s.as_bytes().to_vec(),
        }
    }
}

impl From<String> for JsonString {
    fn from(s: String) -> Self {
        JsonString {
            bytes: s.into_bytes(),
        }
    }
}

impl PartialEq<str> for JsonString {
    fn eq(&self, other: &str) -> bool {
        self.bytes == other.as_bytes()
    }
}

impl PartialEq<&str> for JsonString {
    fn eq(&self, other: &&str) -> bool {
        self.bytes == other.as_bytes()
    }
}

impl fmt::Debug for JsonString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.to_string_lossy(), f)
    }
}

impl fmt::Display for JsonString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string_lossy())
    }
}
