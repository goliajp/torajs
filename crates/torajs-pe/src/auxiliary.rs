//! The 18-byte auxiliary symbol records a linker reads: the section
//! definition (with the COMDAT selection) and the weak external.
//!
//! ```text
//!   section definition (after a STATIC section symbol)
//!   offset size name
//!     0     4  Length               the section's size
//!     4     2  NumberOfRelocations
//!     6     2  NumberOfLinenumbers
//!     8     4  CheckSum             COMDAT checksum
//!    12     2  Number               1-based section the COMDAT
//!                                   associates with (ASSOCIATIVE)
//!    14     1  Selection            IMAGE_COMDAT_SELECT_*
//!    15     3  unused
//!
//!   weak external (after a WEAK_EXTERNAL symbol)
//!     0     4  TagIndex             symbol index of the fallback
//!     4     4  Characteristics      IMAGE_WEAK_EXTERN_SEARCH_*
//!     8    10  unused
//! ```

use crate::error::{ParseError, need};
use crate::le::{put, u16_at, u32_at};

/// Any second definition of the COMDAT symbol is an error.
pub const IMAGE_COMDAT_SELECT_NODUPLICATES: u8 = 1;
/// Keep any one of the definitions.
pub const IMAGE_COMDAT_SELECT_ANY: u8 = 2;
/// Keep any one; the definitions must have the same size.
pub const IMAGE_COMDAT_SELECT_SAME_SIZE: u8 = 3;
/// Keep any one; the definitions must have the same checksum.
pub const IMAGE_COMDAT_SELECT_EXACT_MATCH: u8 = 4;
/// Linked if and only if the section `Number` names is linked.
pub const IMAGE_COMDAT_SELECT_ASSOCIATIVE: u8 = 5;
/// Keep the largest definition.
pub const IMAGE_COMDAT_SELECT_LARGEST: u8 = 6;

/// Do not search libraries for the weak symbol.
pub const IMAGE_WEAK_EXTERN_SEARCH_NOLIBRARY: u32 = 1;
/// Search libraries for the weak symbol.
pub const IMAGE_WEAK_EXTERN_SEARCH_LIBRARY: u32 = 2;
/// The weak symbol is an alias of the tag symbol.
pub const IMAGE_WEAK_EXTERN_SEARCH_ALIAS: u32 = 3;
/// An anti-dependency alias.
pub const IMAGE_WEAK_EXTERN_ANTI_DEPENDENCY: u32 = 4;

/// The section definition auxiliary record, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AuxSectionDefinition {
    /// `Length`.
    pub length: u32,
    /// `NumberOfRelocations`.
    pub number_of_relocations: u16,
    /// `NumberOfLinenumbers`.
    pub number_of_linenumbers: u16,
    /// `CheckSum`.
    pub check_sum: u32,
    /// `Number`.
    pub number: u16,
    /// `Selection`.
    pub selection: u8,
}

impl AuxSectionDefinition {
    /// On-disk size.
    pub const SIZE: usize = 18;

    /// Decode the record at the start of `b`.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        Ok(Self {
            length: u32_at(b, 0),
            number_of_relocations: u16_at(b, 4),
            number_of_linenumbers: u16_at(b, 6),
            check_sum: u32_at(b, 8),
            number: u16_at(b, 12),
            selection: b[14],
        })
    }

    /// Encode to the on-disk form, the unused bytes zero.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.length.to_le_bytes());
        put(&mut o, 4, &self.number_of_relocations.to_le_bytes());
        put(&mut o, 6, &self.number_of_linenumbers.to_le_bytes());
        put(&mut o, 8, &self.check_sum.to_le_bytes());
        put(&mut o, 12, &self.number.to_le_bytes());
        o[14] = self.selection;
        o
    }
}

/// The weak external auxiliary record, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AuxWeakExternal {
    /// `TagIndex`.
    pub tag_index: u32,
    /// `Characteristics`.
    pub characteristics: u32,
}

impl AuxWeakExternal {
    /// On-disk size.
    pub const SIZE: usize = 18;

    /// Decode the record at the start of `b`.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        Ok(Self {
            tag_index: u32_at(b, 0),
            characteristics: u32_at(b, 4),
        })
    }

    /// Encode to the on-disk form, the unused bytes zero.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.tag_index.to_le_bytes());
        put(&mut o, 4, &self.characteristics.to_le_bytes());
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_definition_round_trips() {
        let a = AuxSectionDefinition {
            length: 0x40,
            number_of_relocations: 2,
            number_of_linenumbers: 0,
            check_sum: 0xdead_beef,
            number: 3,
            selection: IMAGE_COMDAT_SELECT_ASSOCIATIVE,
        };
        let b = a.to_bytes();
        assert_eq!(b[12..], [3, 0, 5, 0, 0, 0]);
        assert_eq!(AuxSectionDefinition::parse(&b), Ok(a));
        assert_eq!(
            AuxSectionDefinition::parse(&b[..17]),
            Err(ParseError::Truncated { need: 18, got: 17 })
        );
    }

    #[test]
    fn weak_external_round_trips() {
        let w = AuxWeakExternal {
            tag_index: 7,
            characteristics: IMAGE_WEAK_EXTERN_SEARCH_ALIAS,
        };
        let b = w.to_bytes();
        assert_eq!(b[..8], [7, 0, 0, 0, 3, 0, 0, 0]);
        assert_eq!(b[8..], [0; 10]);
        assert_eq!(AuxWeakExternal::parse(&b), Ok(w));
    }

    #[test]
    fn constants_match_the_specification() {
        let sel = [
            IMAGE_COMDAT_SELECT_NODUPLICATES,
            IMAGE_COMDAT_SELECT_ANY,
            IMAGE_COMDAT_SELECT_SAME_SIZE,
            IMAGE_COMDAT_SELECT_EXACT_MATCH,
            IMAGE_COMDAT_SELECT_ASSOCIATIVE,
            IMAGE_COMDAT_SELECT_LARGEST,
        ];
        for (i, s) in sel.iter().enumerate() {
            assert_eq!(usize::from(*s), i + 1);
        }
        let weak = [
            IMAGE_WEAK_EXTERN_SEARCH_NOLIBRARY,
            IMAGE_WEAK_EXTERN_SEARCH_LIBRARY,
            IMAGE_WEAK_EXTERN_SEARCH_ALIAS,
            IMAGE_WEAK_EXTERN_ANTI_DEPENDENCY,
        ];
        for (i, w) in weak.iter().enumerate() {
            assert_eq!(*w as usize, i + 1);
        }
    }
}
