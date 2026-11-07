//! `IMAGE_FILE_HEADER` — the 20-byte COFF file header that starts an
//! object file and follows the PE signature in an image — with the
//! machine types and the characteristics flags.
//!
//! ```text
//!   offset size name                  note
//!     0     2  Machine               IMAGE_FILE_MACHINE_*
//!     2     2  NumberOfSections
//!     4     4  TimeDateStamp         seconds since 1970, 0 for
//!                                    reproducible output
//!     8     4  PointerToSymbolTable  file offset, 0 when none
//!    12     4  NumberOfSymbols       records, auxiliary ones included;
//!                                    the string table follows them
//!    16     2  SizeOfOptionalHeader  0 in an object, 240 in a PE32+
//!                                    image with 16 data directories
//!    18     2  Characteristics       IMAGE_FILE_*
//! ```

use crate::error::{ParseError, need};
use crate::le::{put, u16_at, u32_at};

/// `Machine`: any machine (an object with no code, an import object
/// of a resource).
pub const IMAGE_FILE_MACHINE_UNKNOWN: u16 = 0x0;
/// `Machine`: x64.
pub const IMAGE_FILE_MACHINE_AMD64: u16 = 0x8664;
/// `Machine`: ARM64, little-endian.
pub const IMAGE_FILE_MACHINE_ARM64: u16 = 0xaa64;

/// Image only: no base relocations, must load at its preferred base.
pub const IMAGE_FILE_RELOCS_STRIPPED: u16 = 0x0001;
/// Image only: valid and can be run.
pub const IMAGE_FILE_EXECUTABLE_IMAGE: u16 = 0x0002;
/// Deprecated: COFF line numbers removed.
pub const IMAGE_FILE_LINE_NUMS_STRIPPED: u16 = 0x0004;
/// Deprecated: COFF local symbols removed.
pub const IMAGE_FILE_LOCAL_SYMS_STRIPPED: u16 = 0x0008;
/// Deprecated: aggressively trim the working set.
pub const IMAGE_FILE_AGGRESSIVE_WS_TRIM: u16 = 0x0010;
/// Can handle addresses above 2 GB.
pub const IMAGE_FILE_LARGE_ADDRESS_AWARE: u16 = 0x0020;
/// Deprecated: little-endian.
pub const IMAGE_FILE_BYTES_REVERSED_LO: u16 = 0x0080;
/// 32-bit word architecture.
pub const IMAGE_FILE_32BIT_MACHINE: u16 = 0x0100;
/// Debugging information removed from the image.
pub const IMAGE_FILE_DEBUG_STRIPPED: u16 = 0x0200;
/// On removable media: copy to the swap file and run from there.
pub const IMAGE_FILE_REMOVABLE_RUN_FROM_SWAP: u16 = 0x0400;
/// On network media: copy to the swap file and run from there.
pub const IMAGE_FILE_NET_RUN_FROM_SWAP: u16 = 0x0800;
/// A system file, not a user program.
pub const IMAGE_FILE_SYSTEM: u16 = 0x1000;
/// A dynamic-link library.
pub const IMAGE_FILE_DLL: u16 = 0x2000;
/// Runs only on a uniprocessor machine.
pub const IMAGE_FILE_UP_SYSTEM_ONLY: u16 = 0x4000;
/// Deprecated: big-endian.
pub const IMAGE_FILE_BYTES_REVERSED_HI: u16 = 0x8000;

/// `IMAGE_FILE_HEADER`, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CoffFileHeader {
    /// `Machine`.
    pub machine: u16,
    /// `NumberOfSections`.
    pub number_of_sections: u16,
    /// `TimeDateStamp`.
    pub time_date_stamp: u32,
    /// `PointerToSymbolTable`.
    pub pointer_to_symbol_table: u32,
    /// `NumberOfSymbols`.
    pub number_of_symbols: u32,
    /// `SizeOfOptionalHeader`.
    pub size_of_optional_header: u16,
    /// `Characteristics`.
    pub characteristics: u16,
}

impl CoffFileHeader {
    /// On-disk size.
    pub const SIZE: usize = 20;

    /// Decode the header at the start of `b`.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        Ok(Self {
            machine: u16_at(b, 0),
            number_of_sections: u16_at(b, 2),
            time_date_stamp: u32_at(b, 4),
            pointer_to_symbol_table: u32_at(b, 8),
            number_of_symbols: u32_at(b, 12),
            size_of_optional_header: u16_at(b, 16),
            characteristics: u16_at(b, 18),
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.machine.to_le_bytes());
        put(&mut o, 2, &self.number_of_sections.to_le_bytes());
        put(&mut o, 4, &self.time_date_stamp.to_le_bytes());
        put(&mut o, 8, &self.pointer_to_symbol_table.to_le_bytes());
        put(&mut o, 12, &self.number_of_symbols.to_le_bytes());
        put(&mut o, 16, &self.size_of_optional_header.to_le_bytes());
        put(&mut o, 18, &self.characteristics.to_le_bytes());
        o
    }

    /// The file offset just past the symbol table, where the string
    /// table starts; `None` when there is no symbol table.
    pub fn string_table_offset(&self) -> Option<u64> {
        if self.pointer_to_symbol_table == 0 {
            return None;
        }
        Some(
            u64::from(self.pointer_to_symbol_table)
                + u64::from(self.number_of_symbols) * crate::CoffSymbol::SIZE as u64,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let h = CoffFileHeader {
            machine: IMAGE_FILE_MACHINE_AMD64,
            number_of_sections: 3,
            time_date_stamp: 0x6543_2100,
            pointer_to_symbol_table: 0x400,
            number_of_symbols: 10,
            size_of_optional_header: 240,
            characteristics: IMAGE_FILE_EXECUTABLE_IMAGE | IMAGE_FILE_LARGE_ADDRESS_AWARE,
        };
        let b = h.to_bytes();
        assert_eq!(b[..2], [0x64, 0x86]);
        assert_eq!(CoffFileHeader::parse(&b), Ok(h));
        assert_eq!(h.string_table_offset(), Some(0x400 + 180));
        let none = CoffFileHeader {
            pointer_to_symbol_table: 0,
            ..h
        };
        assert_eq!(none.string_table_offset(), None);
        assert_eq!(
            CoffFileHeader::parse(&b[..19]),
            Err(ParseError::Truncated { need: 20, got: 19 })
        );
    }

    #[test]
    fn constants_match_the_specification() {
        assert_eq!(IMAGE_FILE_MACHINE_ARM64.to_le_bytes(), [0x64, 0xaa]);
        let flags = [
            IMAGE_FILE_RELOCS_STRIPPED,
            IMAGE_FILE_EXECUTABLE_IMAGE,
            IMAGE_FILE_LINE_NUMS_STRIPPED,
            IMAGE_FILE_LOCAL_SYMS_STRIPPED,
            IMAGE_FILE_AGGRESSIVE_WS_TRIM,
            IMAGE_FILE_LARGE_ADDRESS_AWARE,
            IMAGE_FILE_BYTES_REVERSED_LO,
            IMAGE_FILE_32BIT_MACHINE,
            IMAGE_FILE_DEBUG_STRIPPED,
            IMAGE_FILE_REMOVABLE_RUN_FROM_SWAP,
            IMAGE_FILE_NET_RUN_FROM_SWAP,
            IMAGE_FILE_SYSTEM,
            IMAGE_FILE_DLL,
            IMAGE_FILE_UP_SYSTEM_ONLY,
            IMAGE_FILE_BYTES_REVERSED_HI,
        ];
        // every bit but 0x0040, which the specification reserves
        let all = flags.iter().fold(0u16, |a, f| {
            assert_eq!(f.count_ones(), 1);
            assert_eq!(a & f, 0);
            a | f
        });
        assert_eq!(all, !0x0040);
    }
}
