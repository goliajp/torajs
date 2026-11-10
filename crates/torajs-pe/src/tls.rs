//! `IMAGE_TLS_DIRECTORY64` — the 40-byte thread-local storage
//! directory of a PE32+ image.
//!
//! ```text
//!   offset size name                  note (addresses are VAs, so a
//!                                     relocatable image has base
//!                                     relocations on them)
//!     0     8  StartAddressOfRawData  start of the TLS template
//!     8     8  EndAddressOfRawData    one past its last byte
//!    16     8  AddressOfIndex         where the loader stores the
//!                                     module's TLS index
//!    24     8  AddressOfCallBacks     NULL-terminated array of
//!                                     PIMAGE_TLS_CALLBACK
//!    32     4  SizeOfZeroFill         zero bytes after the template
//!    36     4  Characteristics        IMAGE_SCN_ALIGN_* of the block
//! ```

use crate::error::{ParseError, need};
use crate::le::{put, u32_at, u64_at};

/// `IMAGE_TLS_DIRECTORY64`, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TlsDirectory64 {
    /// `StartAddressOfRawData`.
    pub start_address_of_raw_data: u64,
    /// `EndAddressOfRawData`.
    pub end_address_of_raw_data: u64,
    /// `AddressOfIndex`.
    pub address_of_index: u64,
    /// `AddressOfCallBacks`.
    pub address_of_call_backs: u64,
    /// `SizeOfZeroFill`.
    pub size_of_zero_fill: u32,
    /// `Characteristics`.
    pub characteristics: u32,
}

impl TlsDirectory64 {
    /// On-disk size.
    pub const SIZE: usize = 40;

    /// Decode the directory at the start of `b`.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        Ok(Self {
            start_address_of_raw_data: u64_at(b, 0),
            end_address_of_raw_data: u64_at(b, 8),
            address_of_index: u64_at(b, 16),
            address_of_call_backs: u64_at(b, 24),
            size_of_zero_fill: u32_at(b, 32),
            characteristics: u32_at(b, 36),
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.start_address_of_raw_data.to_le_bytes());
        put(&mut o, 8, &self.end_address_of_raw_data.to_le_bytes());
        put(&mut o, 16, &self.address_of_index.to_le_bytes());
        put(&mut o, 24, &self.address_of_call_backs.to_le_bytes());
        put(&mut o, 32, &self.size_of_zero_fill.to_le_bytes());
        put(&mut o, 36, &self.characteristics.to_le_bytes());
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::section::IMAGE_SCN_ALIGN_8BYTES;

    #[test]
    fn round_trips() {
        let t = TlsDirectory64 {
            start_address_of_raw_data: 0x1_4000_7000,
            end_address_of_raw_data: 0x1_4000_7010,
            address_of_index: 0x1_4000_6040,
            address_of_call_backs: 0x1_4000_5000,
            size_of_zero_fill: 0x20,
            characteristics: IMAGE_SCN_ALIGN_8BYTES,
        };
        let b = t.to_bytes();
        assert_eq!(b[..8], 0x1_4000_7000u64.to_le_bytes());
        assert_eq!(b[36..], [0, 0, 0x40, 0]);
        assert_eq!(TlsDirectory64::parse(&b), Ok(t));
        assert_eq!(
            TlsDirectory64::parse(&b[..39]),
            Err(ParseError::Truncated { need: 40, got: 39 })
        );
    }
}
