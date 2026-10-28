//! `Elf64_Shdr` — one 64-byte entry of the section header table — and
//! the section types, flags and reserved indices.
//!
//! ```text
//!   offset size name
//!     0     4  sh_name       offset into the section-name string table
//!     4     4  sh_type       SHT_*
//!     8     8  sh_flags      SHF_*
//!    16     8  sh_addr
//!    24     8  sh_offset     file offset of the payload
//!    32     8  sh_size       payload size (no file bytes for SHT_NOBITS)
//!    40     4  sh_link       type-dependent section index
//!    44     4  sh_info       type-dependent: for SHT_RELA the section
//!                            the relocations apply to; for SHT_SYMTAB
//!                            one past the last local symbol
//!    48     8  sh_addralign
//!    56     8  sh_entsize    record size of a table section
//! ```

use crate::error::{ParseError, need};
use crate::le::{put, u32_at, u64_at};

/// Unused entry; section 0 is always one.
pub const SHT_NULL: u32 = 0;
/// Program-defined bytes (code, data, read-only data).
pub const SHT_PROGBITS: u32 = 1;
/// Symbol table.
pub const SHT_SYMTAB: u32 = 2;
/// String table.
pub const SHT_STRTAB: u32 = 3;
/// Relocations with explicit addends (`Elf64_Rela`).
pub const SHT_RELA: u32 = 4;
/// Occupies memory, no file bytes (`.bss`, `.tbss`).
pub const SHT_NOBITS: u32 = 8;
/// Relocations without addends (`Elf64_Rel`).
pub const SHT_REL: u32 = 9;
/// Array of initializer function pointers.
pub const SHT_INIT_ARRAY: u32 = 14;
/// Array of termination function pointers.
pub const SHT_FINI_ARRAY: u32 = 15;
/// Array of function pointers run before every initializer.
pub const SHT_PREINIT_ARRAY: u32 = 16;
/// Section group (COMDAT).
pub const SHT_GROUP: u32 = 17;
/// Extended section indices for a symbol table.
pub const SHT_SYMTAB_SHNDX: u32 = 18;

/// Writable at run time.
pub const SHF_WRITE: u64 = 0x1;
/// Occupies memory at run time.
pub const SHF_ALLOC: u64 = 0x2;
/// Machine instructions.
pub const SHF_EXECINSTR: u64 = 0x4;
/// Elements may be merged with equal ones.
pub const SHF_MERGE: u64 = 0x10;
/// Elements are NUL-terminated strings.
pub const SHF_STRINGS: u64 = 0x20;
/// `sh_info` holds a section index.
pub const SHF_INFO_LINK: u64 = 0x40;
/// Member of a section group.
pub const SHF_GROUP: u64 = 0x200;
/// Thread-local storage template.
pub const SHF_TLS: u64 = 0x400;

/// Undefined section: an undefined symbol's `st_shndx`.
pub const SHN_UNDEF: u16 = 0;
/// First reserved index.
pub const SHN_LORESERVE: u16 = 0xff00;
/// Absolute symbol: the value is not relocated.
pub const SHN_ABS: u16 = 0xfff1;
/// Common symbol, allocated by the linker.
pub const SHN_COMMON: u16 = 0xfff2;
/// The real index is in the `SHT_SYMTAB_SHNDX` section.
pub const SHN_XINDEX: u16 = 0xffff;

/// `Elf64_Shdr`, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Elf64Shdr {
    /// `sh_name`.
    pub name: u32,
    /// `sh_type`.
    pub kind: u32,
    /// `sh_flags`.
    pub flags: u64,
    /// `sh_addr`.
    pub addr: u64,
    /// `sh_offset`.
    pub offset: u64,
    /// `sh_size`.
    pub size: u64,
    /// `sh_link`.
    pub link: u32,
    /// `sh_info`.
    pub info: u32,
    /// `sh_addralign`.
    pub addralign: u64,
    /// `sh_entsize`.
    pub entsize: u64,
}

impl Elf64Shdr {
    /// On-disk size.
    pub const SIZE: usize = 64;

    /// Decode the entry at the start of `b`.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        Ok(Self {
            name: u32_at(b, 0),
            kind: u32_at(b, 4),
            flags: u64_at(b, 8),
            addr: u64_at(b, 16),
            offset: u64_at(b, 24),
            size: u64_at(b, 32),
            link: u32_at(b, 40),
            info: u32_at(b, 44),
            addralign: u64_at(b, 48),
            entsize: u64_at(b, 56),
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.name.to_le_bytes());
        put(&mut o, 4, &self.kind.to_le_bytes());
        put(&mut o, 8, &self.flags.to_le_bytes());
        put(&mut o, 16, &self.addr.to_le_bytes());
        put(&mut o, 24, &self.offset.to_le_bytes());
        put(&mut o, 32, &self.size.to_le_bytes());
        put(&mut o, 40, &self.link.to_le_bytes());
        put(&mut o, 44, &self.info.to_le_bytes());
        put(&mut o, 48, &self.addralign.to_le_bytes());
        put(&mut o, 56, &self.entsize.to_le_bytes());
        o
    }

    /// Whether the section has bytes in the file.
    pub fn has_file_bytes(&self) -> bool {
        self.kind != SHT_NOBITS && self.kind != SHT_NULL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let s = Elf64Shdr {
            name: 11,
            kind: SHT_RELA,
            flags: SHF_INFO_LINK,
            addr: 0,
            offset: 0x400,
            size: 48,
            link: 3,
            info: 2,
            addralign: 8,
            entsize: 24,
        };
        assert_eq!(Elf64Shdr::parse(&s.to_bytes()), Ok(s));
        assert_eq!(
            Elf64Shdr::parse(&s.to_bytes()[..63]),
            Err(ParseError::Truncated { need: 64, got: 63 })
        );
        assert!(s.has_file_bytes());
    }
}
