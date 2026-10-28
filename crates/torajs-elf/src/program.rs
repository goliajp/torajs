//! `Elf64_Phdr` and the program header constants of the System V
//! gABI and the GNU extensions a Linux kernel reads.
//!
//! References:
//! - System V gABI, Book III, "Program Header"
//! - `<elf.h>` (`Elf64_Phdr`, `PT_*`, `PF_*`)

use crate::error::{ParseError, need};
use crate::le::{put, u32_at, u64_at};

/// `PT_NULL`: an unused entry.
pub const PT_NULL: u32 = 0;
/// `PT_LOAD`: a loadable segment.
pub const PT_LOAD: u32 = 1;
/// `PT_TLS`: the thread-local storage template.
pub const PT_TLS: u32 = 7;
/// `PT_GNU_STACK`: the stack's permissions, in `p_flags`.
pub const PT_GNU_STACK: u32 = 0x6474_e551;

/// `PF_X`: execute.
pub const PF_X: u32 = 0x1;
/// `PF_W`: write.
pub const PF_W: u32 = 0x2;
/// `PF_R`: read.
pub const PF_R: u32 = 0x4;

/// `Elf64_Phdr`, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Elf64Phdr {
    /// `p_type`.
    pub kind: u32,
    /// `p_flags`.
    pub flags: u32,
    /// `p_offset`.
    pub offset: u64,
    /// `p_vaddr`.
    pub vaddr: u64,
    /// `p_paddr`.
    pub paddr: u64,
    /// `p_filesz`.
    pub filesz: u64,
    /// `p_memsz`.
    pub memsz: u64,
    /// `p_align`.
    pub align: u64,
}

impl Elf64Phdr {
    /// On-disk size.
    pub const SIZE: usize = 56;

    /// Decode the entry at the start of `b`.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        Ok(Self {
            kind: u32_at(b, 0),
            flags: u32_at(b, 4),
            offset: u64_at(b, 8),
            vaddr: u64_at(b, 16),
            paddr: u64_at(b, 24),
            filesz: u64_at(b, 32),
            memsz: u64_at(b, 40),
            align: u64_at(b, 48),
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.kind.to_le_bytes());
        put(&mut o, 4, &self.flags.to_le_bytes());
        put(&mut o, 8, &self.offset.to_le_bytes());
        put(&mut o, 16, &self.vaddr.to_le_bytes());
        put(&mut o, 24, &self.paddr.to_le_bytes());
        put(&mut o, 32, &self.filesz.to_le_bytes());
        put(&mut o, 40, &self.memsz.to_le_bytes());
        put(&mut o, 48, &self.align.to_le_bytes());
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_elf_h() {
        assert_eq!((PT_NULL, PT_LOAD, PT_TLS), (0, 1, 7));
        assert_eq!(PT_GNU_STACK, 0x6474e551);
        assert_eq!((PF_X, PF_W, PF_R), (1, 2, 4));
    }

    #[test]
    fn parse_reads_back_what_to_bytes_wrote() {
        let h = Elf64Phdr {
            kind: PT_LOAD,
            flags: PF_R | PF_X,
            offset: 0,
            vaddr: 0x40_0000,
            paddr: 0x40_0000,
            filesz: 0x1234,
            memsz: 0x1234,
            align: 0x1_0000,
        };
        let b = h.to_bytes();
        assert_eq!(&b[16..24], &0x40_0000u64.to_le_bytes());
        assert_eq!(Elf64Phdr::parse(&b).unwrap(), h);
        assert_eq!(
            Elf64Phdr::parse(&b[..55]).unwrap_err(),
            ParseError::Truncated { need: 56, got: 55 }
        );
    }
}
