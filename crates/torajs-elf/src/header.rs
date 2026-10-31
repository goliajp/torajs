//! `Elf64_Ehdr` — the 64-byte header every ELF64 file starts with.
//!
//! ```text
//!   offset size name         note
//!     0    16  e_ident       magic, class, data, version, OS ABI
//!    16     2  e_type        ET_REL (object), ET_EXEC (executable)
//!    18     2  e_machine     EM_AARCH64 = 183
//!    20     4  e_version     EV_CURRENT = 1
//!    24     8  e_entry       entry point virtual address
//!    32     8  e_phoff       file offset of the program headers
//!    40     8  e_shoff       file offset of the section headers
//!    48     4  e_flags       processor-specific, 0 on AArch64
//!    52     2  e_ehsize      64
//!    54     2  e_phentsize   56
//!    56     2  e_phnum
//!    58     2  e_shentsize   64
//!    60     2  e_shnum       0 when the count does not fit: then
//!                            section 0's `sh_size` holds it
//!    62     2  e_shstrndx    SHN_XINDEX when it does not fit: then
//!                            section 0's `sh_link` holds it
//! ```

use crate::error::{ParseError, need};
use crate::le::{put, u16_at, u32_at, u64_at};

/// Length of `e_ident`.
pub const EI_NIDENT: usize = 16;
/// The four magic bytes `e_ident[0..4]`.
pub const ELFMAG: [u8; 4] = *b"\x7fELF";
/// Index of the file class byte in `e_ident`.
pub const EI_CLASS: usize = 4;
/// Index of the data encoding byte in `e_ident`.
pub const EI_DATA: usize = 5;
/// Index of the ident version byte in `e_ident`.
pub const EI_VERSION: usize = 6;
/// `e_ident[EI_CLASS]`: 64-bit objects.
pub const ELFCLASS64: u8 = 2;
/// `e_ident[EI_DATA]`: two's complement, little-endian.
pub const ELFDATA2LSB: u8 = 1;
/// `e_version` and `e_ident[EI_VERSION]`: the current version.
pub const EV_CURRENT: u8 = 1;
/// `e_type`: relocatable object, what a static archive member is.
pub const ET_REL: u16 = 1;
/// `e_type`: executable.
pub const ET_EXEC: u16 = 2;
/// `e_machine`: Arm 64-bit.
pub const EM_AARCH64: u16 = 183;
/// `e_machine`: AMD x86-64.
pub const EM_X86_64: u16 = 62;

/// `Elf64_Ehdr`, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Elf64Ehdr {
    /// `e_ident`.
    pub ident: [u8; EI_NIDENT],
    /// `e_type`.
    pub kind: u16,
    /// `e_machine`.
    pub machine: u16,
    /// `e_version`.
    pub version: u32,
    /// `e_entry`.
    pub entry: u64,
    /// `e_phoff`.
    pub phoff: u64,
    /// `e_shoff`.
    pub shoff: u64,
    /// `e_flags`.
    pub flags: u32,
    /// `e_ehsize`.
    pub ehsize: u16,
    /// `e_phentsize`.
    pub phentsize: u16,
    /// `e_phnum`.
    pub phnum: u16,
    /// `e_shentsize`.
    pub shentsize: u16,
    /// `e_shnum`.
    pub shnum: u16,
    /// `e_shstrndx`.
    pub shstrndx: u16,
}

impl Elf64Ehdr {
    /// On-disk size.
    pub const SIZE: usize = 64;

    /// Decode the header at the start of `b`, checking the magic, the
    /// class and the byte order (the only encoding this crate reads).
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        if b[..4] != ELFMAG {
            return Err(ParseError::BadMagic);
        }
        if b[EI_CLASS] != ELFCLASS64 {
            return Err(ParseError::NotClass64(b[EI_CLASS]));
        }
        if b[EI_DATA] != ELFDATA2LSB {
            return Err(ParseError::NotLittleEndian(b[EI_DATA]));
        }
        let mut ident = [0u8; EI_NIDENT];
        ident.copy_from_slice(&b[..EI_NIDENT]);
        Ok(Self {
            ident,
            kind: u16_at(b, 16),
            machine: u16_at(b, 18),
            version: u32_at(b, 20),
            entry: u64_at(b, 24),
            phoff: u64_at(b, 32),
            shoff: u64_at(b, 40),
            flags: u32_at(b, 48),
            ehsize: u16_at(b, 52),
            phentsize: u16_at(b, 54),
            phnum: u16_at(b, 56),
            shentsize: u16_at(b, 58),
            shnum: u16_at(b, 60),
            shstrndx: u16_at(b, 62),
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.ident);
        put(&mut o, 16, &self.kind.to_le_bytes());
        put(&mut o, 18, &self.machine.to_le_bytes());
        put(&mut o, 20, &self.version.to_le_bytes());
        put(&mut o, 24, &self.entry.to_le_bytes());
        put(&mut o, 32, &self.phoff.to_le_bytes());
        put(&mut o, 40, &self.shoff.to_le_bytes());
        put(&mut o, 48, &self.flags.to_le_bytes());
        put(&mut o, 52, &self.ehsize.to_le_bytes());
        put(&mut o, 54, &self.phentsize.to_le_bytes());
        put(&mut o, 56, &self.phnum.to_le_bytes());
        put(&mut o, 58, &self.shentsize.to_le_bytes());
        put(&mut o, 60, &self.shnum.to_le_bytes());
        put(&mut o, 62, &self.shstrndx.to_le_bytes());
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Elf64Ehdr {
        let mut ident = [0u8; EI_NIDENT];
        ident[..4].copy_from_slice(&ELFMAG);
        ident[EI_CLASS] = ELFCLASS64;
        ident[EI_DATA] = ELFDATA2LSB;
        ident[EI_VERSION] = EV_CURRENT;
        Elf64Ehdr {
            ident,
            kind: ET_REL,
            machine: EM_AARCH64,
            version: 1,
            entry: 0,
            phoff: 0,
            shoff: 0x1234,
            flags: 0,
            ehsize: 64,
            phentsize: 0,
            phnum: 0,
            shentsize: 64,
            shnum: 9,
            shstrndx: 8,
        }
    }

    #[test]
    fn round_trips() {
        let h = sample();
        assert_eq!(Elf64Ehdr::parse(&h.to_bytes()), Ok(h));
    }

    #[test]
    fn rejects_what_it_does_not_read() {
        let b = sample().to_bytes();
        assert_eq!(
            Elf64Ehdr::parse(&b[..63]),
            Err(ParseError::Truncated { need: 64, got: 63 })
        );
        let mut bad = b;
        bad[0] = 0;
        assert_eq!(Elf64Ehdr::parse(&bad), Err(ParseError::BadMagic));
        let mut bad = b;
        bad[EI_CLASS] = 1;
        assert_eq!(Elf64Ehdr::parse(&bad), Err(ParseError::NotClass64(1)));
        let mut bad = b;
        bad[EI_DATA] = 2;
        assert_eq!(Elf64Ehdr::parse(&bad), Err(ParseError::NotLittleEndian(2)));
    }
}
