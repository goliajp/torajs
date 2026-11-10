//! The WHATWG Encoding Standard's encodings and labels, with decoders
//! to UTF-8 for the legacy single-byte encodings, x-user-defined and
//! UTF-16LE / UTF-16BE.
//!
//! A decoder appends UTF-8 to a `Vec<u8>` and answers [`DecodeError`]
//! where the standard's decoder returns error and the caller asked to
//! be fatal; otherwise it writes U+FFFD there and goes on (the
//! standard's error modes, §4.1). What `TextDecoder` layers on top
//! (BOM stripping, the do-not-flush reset) is the caller's.
//!
//! Every index is its own static and every decoder its own function,
//! so a program links only the ones it names.

#![no_std]

extern crate alloc;

use alloc::vec::Vec;

mod encoding;
pub mod index;
mod label;
pub mod single_byte;
pub mod utf16;

pub use encoding::Encoding;

/// Which decoder an encoding decodes with. A multi-byte encoding that
/// gains a decoder moves to a family of its own.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum Family {
    /// UTF-8, whose decoder `core::str::from_utf8` already is.
    Utf8,
    /// [`single_byte::decode`] with this index.
    SingleByte(&'static single_byte::Index),
    /// [`single_byte::decode_x_user_defined`].
    XUserDefined,
    /// [`utf16::Utf16Decoder`] in this byte order.
    Utf16(utf16::Endian),
    /// A multi-byte CJK encoding: no decoder here yet.
    MultiByte,
    /// The replacement encoding (§14.1), which no API decodes with
    /// besides document loading.
    Replacement,
}

impl Encoding {
    /// The decoder of this encoding.
    pub fn family(self) -> Family {
        if let Some(index) = self.single_byte_index() {
            return Family::SingleByte(index);
        }
        match self {
            Encoding::Utf8 => Family::Utf8,
            Encoding::XUserDefined => Family::XUserDefined,
            Encoding::Utf16le => Family::Utf16(utf16::Endian::Little),
            Encoding::Utf16be => Family::Utf16(utf16::Endian::Big),
            Encoding::Replacement => Family::Replacement,
            // every other encoding of the table is multi-byte
            _ => Family::MultiByte,
        }
    }
}

/// A fatal decoder met input its encoding cannot decode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeError;

impl core::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("the input is not valid in its encoding")
    }
}

impl core::error::Error for DecodeError {}

/// U+FFFD in UTF-8.
const REPLACEMENT: [u8; 3] = [0xEF, 0xBF, 0xBD];

/// Append the scalar value `c` in UTF-8.
fn push_char(out: &mut Vec<u8>, c: char) {
    out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
}

/// A decoder's error step: an error when `fatal`, else one U+FFFD.
fn error(out: &mut Vec<u8>, fatal: bool) -> Result<(), DecodeError> {
    if fatal {
        return Err(DecodeError);
    }
    out.extend_from_slice(&REPLACEMENT);
    Ok(())
}
