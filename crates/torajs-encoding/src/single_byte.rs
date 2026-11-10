//! The single-byte decoder (§9.1) over the legacy single-byte indexes,
//! and the x-user-defined decoder (§14.5.1).
//!
//! Neither keeps state between chunks: every byte is a whole code
//! point.

use alloc::vec::Vec;

use crate::{DecodeError, error, push_char};

/// A legacy single-byte index: the code points of bytes 0x80 to 0xFF.
#[derive(Debug)]
pub struct Index(pub(crate) [u16; 128]);

impl Index {
    /// The code point of `byte`, `None` where the index has no entry.
    pub fn code_point(&self, byte: u8) -> Option<char> {
        match byte {
            0x00..=0x7F => Some(char::from(byte)),
            // 0 marks no entry: no index maps a byte to U+0000
            _ => match self.0[usize::from(byte - 0x80)] {
                0 => None,
                cp => char::from_u32(u32::from(cp)),
            },
        }
    }
}

/// Decode `input` with `index`, appending UTF-8 to `out`. A byte the
/// index has no entry for is an error.
pub fn decode(
    index: &Index,
    input: &[u8],
    fatal: bool,
    out: &mut Vec<u8>,
) -> Result<(), DecodeError> {
    out.reserve(input.len());
    for &b in input {
        match index.code_point(b) {
            Some(c) => push_char(out, c),
            None => error(out, fatal)?,
        }
    }
    Ok(())
}

/// Decode `input` as x-user-defined: ASCII as itself, each byte 0x80 to
/// 0xFF as U+F780 to U+F7FF. It never errs.
pub fn decode_x_user_defined(input: &[u8], out: &mut Vec<u8>) {
    out.reserve(input.len());
    for &b in input {
        let cp = match b {
            0x00..=0x7F => u32::from(b),
            _ => 0xF780 + u32::from(b - 0x80),
        };
        // SAFETY: U+0000 to U+007F and U+F780 to U+F7FF are scalar values
        push_char(out, unsafe { char::from_u32_unchecked(cp) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Encoding;
    use alloc::string::String;

    fn decoded(e: Encoding, input: &[u8], fatal: bool) -> Result<String, DecodeError> {
        let mut out = Vec::new();
        let index = e.single_byte_index().expect("a single-byte encoding");
        decode(index, input, fatal, &mut out)?;
        Ok(String::from_utf8(out).expect("utf-8 out"))
    }

    #[test]
    fn every_single_byte_encoding_has_an_index() {
        let single = (Encoding::ALL.iter()).filter(|e| e.single_byte_index().is_some());
        assert_eq!(single.count(), 28);
        assert!(Encoding::Utf8.single_byte_index().is_none());
        assert!(Encoding::XUserDefined.single_byte_index().is_none());
        // ISO-8859-8-I decodes as ISO-8859-8
        let (a, b) = (Encoding::Iso8859_8, Encoding::Iso8859_8I);
        assert!(core::ptr::eq(
            a.single_byte_index().unwrap(),
            b.single_byte_index().unwrap()
        ));
    }

    #[test]
    fn indexes_hold_the_standards_code_points() {
        let e = Encoding::Windows1252;
        assert_eq!(
            decoded(e, b"A\x80\x81\x9F\xA0\xFF", false),
            Ok("A\u{20AC}\u{81}\u{178}\u{A0}\u{FF}".into())
        );
        assert_eq!(
            decoded(Encoding::Koi8R, b"\xC1\xFF", false),
            Ok("\u{430}\u{42A}".into())
        );
        assert_eq!(
            decoded(Encoding::Ibm866, b"\x80\xFF", false),
            Ok("\u{410}\u{A0}".into())
        );
        assert_eq!(
            decoded(Encoding::Macintosh, b"\x80\xF0", false),
            Ok("\u{C4}\u{F8FF}".into())
        );
    }

    #[test]
    fn a_byte_without_an_entry_is_an_error() {
        // windows-874 has no entry for 0xDB
        let e = Encoding::Windows874;
        assert_eq!(decoded(e, b"a\xDBb", false), Ok("a\u{FFFD}b".into()));
        assert_eq!(decoded(e, b"a\xDBb", true), Err(DecodeError));
        assert_eq!(decoded(e, b"a\xA1b", true), Ok("a\u{E01}b".into()));
    }

    #[test]
    fn x_user_defined_maps_high_bytes_to_private_use() {
        let mut out = Vec::new();
        decode_x_user_defined(b"A\x80\xFF", &mut out);
        assert_eq!(out, "A\u{F780}\u{F7FF}".as_bytes());
    }
}
