//! `IMAGE_RELOCATION` — one 10-byte COFF relocation of an object
//! section — and the x64 relocation types.
//!
//! ```text
//!   offset size name              note
//!     0     4  VirtualAddress    offset of the place in the section
//!                                (the count, in the first record of a
//!                                section with LNK_NRELOC_OVFL)
//!     4     4  SymbolTableIndex  0-based, auxiliary records counted
//!     8     2  Type              IMAGE_REL_AMD64_* on x64
//! ```
//!
//! COFF relocations carry no addend field: the addend is the value
//! already stored at the place. In the descriptions `S` is the
//! symbol's address, `P` the place's address, `ImageBase` the
//! image's base.

use crate::error::{ParseError, need};
use crate::le::{put, u16_at, u32_at};

/// Ignored.
pub const IMAGE_REL_AMD64_ABSOLUTE: u16 = 0x0000;
/// `S`, 64-bit VA.
pub const IMAGE_REL_AMD64_ADDR64: u16 = 0x0001;
/// `S`, 32-bit VA.
pub const IMAGE_REL_AMD64_ADDR32: u16 = 0x0002;
/// `S - ImageBase`, 32-bit RVA.
pub const IMAGE_REL_AMD64_ADDR32NB: u16 = 0x0003;
/// `S - (P + 4)`: relative to the byte after the 32-bit field.
pub const IMAGE_REL_AMD64_REL32: u16 = 0x0004;
/// `S - (P + 5)`: one more byte of instruction follows the field.
pub const IMAGE_REL_AMD64_REL32_1: u16 = 0x0005;
/// `S - (P + 6)`.
pub const IMAGE_REL_AMD64_REL32_2: u16 = 0x0006;
/// `S - (P + 7)`.
pub const IMAGE_REL_AMD64_REL32_3: u16 = 0x0007;
/// `S - (P + 8)`.
pub const IMAGE_REL_AMD64_REL32_4: u16 = 0x0008;
/// `S - (P + 9)`.
pub const IMAGE_REL_AMD64_REL32_5: u16 = 0x0009;
/// The 16-bit 1-based index of the symbol's section (debug info).
pub const IMAGE_REL_AMD64_SECTION: u16 = 0x000a;
/// The 32-bit offset of the symbol from the start of its section
/// (debug info, and thread-local variables within `.tls`).
pub const IMAGE_REL_AMD64_SECREL: u16 = 0x000b;
/// A 7-bit unsigned offset from the base of the symbol's section.
pub const IMAGE_REL_AMD64_SECREL7: u16 = 0x000c;
/// A CLR token.
pub const IMAGE_REL_AMD64_TOKEN: u16 = 0x000d;
/// A 32-bit span-dependent value emitted into the object.
pub const IMAGE_REL_AMD64_SREL32: u16 = 0x000e;
/// Must immediately follow a span-dependent value.
pub const IMAGE_REL_AMD64_PAIR: u16 = 0x000f;
/// A 32-bit span-dependent value applied at link time.
pub const IMAGE_REL_AMD64_SSPAN32: u16 = 0x0010;

/// The name of an x64 relocation type, `None` for one the
/// specification does not define.
pub fn amd64_reloc_name(kind: u16) -> Option<&'static str> {
    Some(match kind {
        IMAGE_REL_AMD64_ABSOLUTE => "IMAGE_REL_AMD64_ABSOLUTE",
        IMAGE_REL_AMD64_ADDR64 => "IMAGE_REL_AMD64_ADDR64",
        IMAGE_REL_AMD64_ADDR32 => "IMAGE_REL_AMD64_ADDR32",
        IMAGE_REL_AMD64_ADDR32NB => "IMAGE_REL_AMD64_ADDR32NB",
        IMAGE_REL_AMD64_REL32 => "IMAGE_REL_AMD64_REL32",
        IMAGE_REL_AMD64_REL32_1 => "IMAGE_REL_AMD64_REL32_1",
        IMAGE_REL_AMD64_REL32_2 => "IMAGE_REL_AMD64_REL32_2",
        IMAGE_REL_AMD64_REL32_3 => "IMAGE_REL_AMD64_REL32_3",
        IMAGE_REL_AMD64_REL32_4 => "IMAGE_REL_AMD64_REL32_4",
        IMAGE_REL_AMD64_REL32_5 => "IMAGE_REL_AMD64_REL32_5",
        IMAGE_REL_AMD64_SECTION => "IMAGE_REL_AMD64_SECTION",
        IMAGE_REL_AMD64_SECREL => "IMAGE_REL_AMD64_SECREL",
        IMAGE_REL_AMD64_SECREL7 => "IMAGE_REL_AMD64_SECREL7",
        IMAGE_REL_AMD64_TOKEN => "IMAGE_REL_AMD64_TOKEN",
        IMAGE_REL_AMD64_SREL32 => "IMAGE_REL_AMD64_SREL32",
        IMAGE_REL_AMD64_PAIR => "IMAGE_REL_AMD64_PAIR",
        IMAGE_REL_AMD64_SSPAN32 => "IMAGE_REL_AMD64_SSPAN32",
        _ => return None,
    })
}

/// `IMAGE_RELOCATION`, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CoffRelocation {
    /// `VirtualAddress`.
    pub virtual_address: u32,
    /// `SymbolTableIndex`.
    pub symbol_table_index: u32,
    /// `Type`.
    pub kind: u16,
}

impl CoffRelocation {
    /// On-disk size.
    pub const SIZE: usize = 10;

    /// Decode the record at the start of `b`.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        Ok(Self {
            virtual_address: u32_at(b, 0),
            symbol_table_index: u32_at(b, 4),
            kind: u16_at(b, 8),
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.virtual_address.to_le_bytes());
        put(&mut o, 4, &self.symbol_table_index.to_le_bytes());
        put(&mut o, 8, &self.kind.to_le_bytes());
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let r = CoffRelocation {
            virtual_address: 0x1c,
            symbol_table_index: 9,
            kind: IMAGE_REL_AMD64_REL32,
        };
        let b = r.to_bytes();
        assert_eq!(b, [0x1c, 0, 0, 0, 9, 0, 0, 0, 4, 0]);
        assert_eq!(CoffRelocation::parse(&b), Ok(r));
        assert_eq!(
            CoffRelocation::parse(&b[..9]),
            Err(ParseError::Truncated { need: 10, got: 9 })
        );
    }

    #[test]
    fn types_are_numbered_and_named_as_specified() {
        let all = [
            IMAGE_REL_AMD64_ABSOLUTE,
            IMAGE_REL_AMD64_ADDR64,
            IMAGE_REL_AMD64_ADDR32,
            IMAGE_REL_AMD64_ADDR32NB,
            IMAGE_REL_AMD64_REL32,
            IMAGE_REL_AMD64_REL32_1,
            IMAGE_REL_AMD64_REL32_2,
            IMAGE_REL_AMD64_REL32_3,
            IMAGE_REL_AMD64_REL32_4,
            IMAGE_REL_AMD64_REL32_5,
            IMAGE_REL_AMD64_SECTION,
            IMAGE_REL_AMD64_SECREL,
            IMAGE_REL_AMD64_SECREL7,
            IMAGE_REL_AMD64_TOKEN,
            IMAGE_REL_AMD64_SREL32,
            IMAGE_REL_AMD64_PAIR,
            IMAGE_REL_AMD64_SSPAN32,
        ];
        for (i, k) in all.iter().enumerate() {
            assert_eq!(usize::from(*k), i);
            let name = amd64_reloc_name(*k).unwrap();
            assert!(name.starts_with("IMAGE_REL_AMD64_"));
        }
        assert_eq!(amd64_reloc_name(0x11), None);
        assert_eq!(
            amd64_reloc_name(IMAGE_REL_AMD64_REL32_5),
            Some("IMAGE_REL_AMD64_REL32_5")
        );
    }
}
