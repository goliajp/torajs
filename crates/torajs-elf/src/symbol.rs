//! `Elf64_Sym` — one 24-byte symbol table entry — with the binding,
//! type and visibility values.
//!
//! ```text
//!   offset size name
//!     0     4  st_name   offset into the linked string table
//!     4     1  st_info   binding << 4 | type
//!     5     1  st_other  visibility in the low 2 bits
//!     6     2  st_shndx  defining section, or SHN_UNDEF / SHN_ABS /
//!                        SHN_COMMON / SHN_XINDEX
//!     8     8  st_value  offset in the section (relocatable object)
//!    16     8  st_size
//! ```
//!
//! Locals come first in a symbol table; `sh_info` of the table's
//! section header is the index of the first non-local.

use crate::error::{ParseError, need};
use crate::le::{put, u16_at, u32_at, u64_at};

/// Binding: not visible outside the object.
pub const STB_LOCAL: u8 = 0;
/// Binding: visible to every object being linked.
pub const STB_GLOBAL: u8 = 1;
/// Binding: global, yields to a global definition.
pub const STB_WEAK: u8 = 2;

/// Type: unspecified.
pub const STT_NOTYPE: u8 = 0;
/// Type: data object.
pub const STT_OBJECT: u8 = 1;
/// Type: function.
pub const STT_FUNC: u8 = 2;
/// Type: the section itself, for section-relative relocations.
pub const STT_SECTION: u8 = 3;
/// Type: source file name.
pub const STT_FILE: u8 = 4;
/// Type: thread-local variable; the value is an offset in the TLS
/// template.
pub const STT_TLS: u8 = 6;

/// Visibility: as the binding says.
pub const STV_DEFAULT: u8 = 0;
/// Visibility: not exported from the linked module.
pub const STV_HIDDEN: u8 = 2;

/// `Elf64_Sym`, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Elf64Sym {
    /// `st_name`.
    pub name: u32,
    /// `st_info`.
    pub info: u8,
    /// `st_other`.
    pub other: u8,
    /// `st_shndx`.
    pub shndx: u16,
    /// `st_value`.
    pub value: u64,
    /// `st_size`.
    pub size: u64,
}

impl Elf64Sym {
    /// On-disk size.
    pub const SIZE: usize = 24;

    /// Decode the entry at the start of `b`.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        Ok(Self {
            name: u32_at(b, 0),
            info: b[4],
            other: b[5],
            shndx: u16_at(b, 6),
            value: u64_at(b, 8),
            size: u64_at(b, 16),
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.name.to_le_bytes());
        o[4] = self.info;
        o[5] = self.other;
        put(&mut o, 6, &self.shndx.to_le_bytes());
        put(&mut o, 8, &self.value.to_le_bytes());
        put(&mut o, 16, &self.size.to_le_bytes());
        o
    }

    /// `ELF64_ST_BIND(st_info)`.
    pub fn bind(&self) -> u8 {
        self.info >> 4
    }

    /// `ELF64_ST_TYPE(st_info)`.
    pub fn kind(&self) -> u8 {
        self.info & 0xf
    }

    /// `ELF64_ST_VISIBILITY(st_other)`.
    pub fn visibility(&self) -> u8 {
        self.other & 0x3
    }

    /// `ELF64_ST_INFO(bind, type)`.
    pub fn info_of(bind: u8, kind: u8) -> u8 {
        (bind << 4) | (kind & 0xf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_splits_info() {
        let s = Elf64Sym {
            name: 5,
            info: Elf64Sym::info_of(STB_WEAK, STT_TLS),
            other: STV_HIDDEN,
            shndx: 4,
            value: 0x18,
            size: 8,
        };
        let back = Elf64Sym::parse(&s.to_bytes()).unwrap();
        assert_eq!(back, s);
        assert_eq!(
            (back.bind(), back.kind(), back.visibility()),
            (STB_WEAK, STT_TLS, STV_HIDDEN)
        );
        assert_eq!(
            Elf64Sym::parse(&[0; 23]),
            Err(ParseError::Truncated { need: 24, got: 23 })
        );
    }
}
