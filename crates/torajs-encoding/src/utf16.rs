//! The shared UTF-16 decoder (§14.2.1) behind UTF-16BE and UTF-16LE.
//!
//! The decoder resumes across chunks: a byte of an incomplete code
//! unit and a high surrogate still waiting for its low half stay in
//! [`Utf16Decoder`] until the next chunk, and the last chunk turns
//! whatever is left into one error.

use alloc::vec::Vec;

use crate::{DecodeError, error, push_char};

/// The byte order of the code units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Endian {
    /// UTF-16LE
    Little,
    /// UTF-16BE
    Big,
}

/// The decoder's state between chunks (its UTF-16 lead byte and lead
/// surrogate).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Utf16Decoder {
    /// The first byte of a code unit whose second byte is yet to come.
    pub lead_byte: Option<u8>,
    /// A high surrogate whose low surrogate is yet to come.
    pub lead_surrogate: Option<u16>,
}

impl Utf16Decoder {
    /// Decode the chunk `input`, appending UTF-8 to `out`; `last` marks
    /// the end of the queue.
    pub fn decode(
        &mut self,
        endian: Endian,
        input: &[u8],
        last: bool,
        fatal: bool,
        out: &mut Vec<u8>,
    ) -> Result<(), DecodeError> {
        out.reserve(input.len() + input.len() / 2);
        for &b in input {
            let Some(lead) = self.lead_byte.take() else {
                self.lead_byte = Some(b);
                continue;
            };
            let unit = match endian {
                Endian::Little => u16::from_le_bytes([lead, b]),
                Endian::Big => u16::from_be_bytes([lead, b]),
            };
            self.unit(unit, fatal, out)?;
        }
        if last && (self.lead_byte.is_some() || self.lead_surrogate.is_some()) {
            *self = Utf16Decoder::default();
            error(out, fatal)?;
        }
        Ok(())
    }

    /// One code unit.
    fn unit(&mut self, unit: u16, fatal: bool, out: &mut Vec<u8>) -> Result<(), DecodeError> {
        if let Some(high) = self.lead_surrogate.take() {
            if (0xDC00..=0xDFFF).contains(&unit) {
                let cp = 0x10000 + ((u32::from(high) - 0xD800) << 10) + (u32::from(unit) - 0xDC00);
                // SAFETY: a high and a low surrogate spell U+10000 to U+10FFFF
                push_char(out, unsafe { char::from_u32_unchecked(cp) });
                return Ok(());
            }
            // the unit goes back to the queue after the error
            error(out, fatal)?;
        }
        match unit {
            0xD800..=0xDBFF => self.lead_surrogate = Some(unit),
            0xDC00..=0xDFFF => error(out, fatal)?,
            // SAFETY: a code unit outside the surrogates is a scalar value
            _ => push_char(out, unsafe { char::from_u32_unchecked(u32::from(unit)) }),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;

    fn whole(endian: Endian, input: &[u8], fatal: bool) -> Result<String, DecodeError> {
        let mut out = Vec::new();
        Utf16Decoder::default().decode(endian, input, true, fatal, &mut out)?;
        Ok(String::from_utf8(out).expect("utf-8 out"))
    }

    #[test]
    fn both_byte_orders() {
        let le = [0x41, 0x00, 0xE9, 0x00, 0x3D, 0xD8, 0x00, 0xDE];
        assert_eq!(
            whole(Endian::Little, &le, true),
            Ok("A\u{E9}\u{1F600}".into())
        );
        let be = [0x00, 0x41, 0x4E, 0x2D, 0xD8, 0x3D, 0xDE, 0x00];
        assert_eq!(
            whole(Endian::Big, &be, true),
            Ok("A\u{4E2D}\u{1F600}".into())
        );
        // the decoder itself keeps a BOM
        assert_eq!(
            whole(Endian::Little, &[0xFF, 0xFE], true),
            Ok("\u{FEFF}".into())
        );
    }

    #[test]
    fn lone_surrogates_and_odd_bytes_are_errors() {
        let le = Endian::Little;
        // a lone low, a high before a non-surrogate, a high before a high
        let input = [
            0x00, 0xDC, 0x00, 0xD8, 0x41, 0x00, 0x00, 0xD8, 0x00, 0xD8, 0x00, 0xDC,
        ];
        assert_eq!(
            whole(le, &input, false),
            Ok("\u{FFFD}\u{FFFD}A\u{FFFD}\u{10000}".into())
        );
        assert_eq!(whole(le, &input, true), Err(DecodeError));
        // an odd byte, a high surrogate and an odd byte: one error each end
        assert_eq!(
            whole(le, &[0x41, 0x00, 0x42], false),
            Ok("A\u{FFFD}".into())
        );
        assert_eq!(whole(le, &[0x00, 0xD8, 0x42], false), Ok("\u{FFFD}".into()));
        assert_eq!(whole(le, &[0x00, 0xD8], true), Err(DecodeError));
    }

    #[test]
    fn a_chunk_boundary_splits_nothing() {
        let le = [0x3D, 0xD8, 0x00, 0xDE, 0x41, 0x00];
        for cut in 0..=le.len() {
            let mut d = Utf16Decoder::default();
            let mut out = Vec::new();
            d.decode(Endian::Little, &le[..cut], false, true, &mut out)
                .expect("decodes");
            d.decode(Endian::Little, &le[cut..], true, true, &mut out)
                .expect("decodes");
            assert_eq!(out, "\u{1F600}A".as_bytes(), "cut at {cut}");
        }
    }
}
