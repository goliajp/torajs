//! The base relocation table (`.reloc`): blocks of
//! `IMAGE_BASE_RELOCATION`, each an 8-byte header for one 4 KB page
//! followed by 2-byte entries.
//!
//! ```text
//!   block header
//!   offset size name
//!     0     4  VirtualAddress (PageRVA)   the page's RVA
//!     4     4  SizeOfBlock                header and entries, a
//!                                         multiple of 4
//!   entry, u16
//!     bits 15..12  type    IMAGE_REL_BASED_*
//!     bits 11..0   offset  from the page's RVA
//! ```
//!
//! A block with an odd number of entries is padded with one
//! `IMAGE_REL_BASED_ABSOLUTE` entry, which the loader skips.

use crate::error::{ParseError, need};
use crate::le::{put, u32_at};

/// Skipped; pads a block to a multiple of 4 bytes.
pub const IMAGE_REL_BASED_ABSOLUTE: u8 = 0;
/// The high 16 bits of the delta added to a 16-bit field.
pub const IMAGE_REL_BASED_HIGH: u8 = 1;
/// The low 16 bits of the delta added to a 16-bit field.
pub const IMAGE_REL_BASED_LOW: u8 = 2;
/// The delta added to a 32-bit field.
pub const IMAGE_REL_BASED_HIGHLOW: u8 = 3;
/// The high 16 bits of the delta, with the next entry's low half.
pub const IMAGE_REL_BASED_HIGHADJ: u8 = 4;
/// The delta added to a 64-bit field.
pub const IMAGE_REL_BASED_DIR64: u8 = 10;

/// The page a block covers.
pub const BASE_RELOCATION_PAGE_SIZE: u32 = 0x1000;

/// `IMAGE_BASE_RELOCATION`, the block header, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BaseRelocationBlock {
    /// `VirtualAddress`.
    pub virtual_address: u32,
    /// `SizeOfBlock`.
    pub size_of_block: u32,
}

impl BaseRelocationBlock {
    /// On-disk size of the header.
    pub const SIZE: usize = 8;

    /// Decode the header at the start of `b`.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        Ok(Self {
            virtual_address: u32_at(b, 0),
            size_of_block: u32_at(b, 4),
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.virtual_address.to_le_bytes());
        put(&mut o, 4, &self.size_of_block.to_le_bytes());
        o
    }

    /// `SizeOfBlock` for `entries` entries, with the padding entry
    /// when `entries` is odd; `None` when the size does not fit a
    /// `u32`. A page holds at most 4096 distinct offsets, so a block
    /// a linker writes stays far below that.
    pub fn size_for(entries: u32) -> Option<u32> {
        entries
            .checked_add(entries & 1)?
            .checked_mul(BaseRelocation::SIZE as u32)?
            .checked_add(Self::SIZE as u32)
    }

    /// The number of entries `SizeOfBlock` says follow the header,
    /// padding included; `None` when it is smaller than the header.
    pub fn entry_count(&self) -> Option<u32> {
        let body = self.size_of_block.checked_sub(Self::SIZE as u32)?;
        Some(body / BaseRelocation::SIZE as u32)
    }
}

/// One base relocation entry, decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BaseRelocation {
    /// `IMAGE_REL_BASED_*`, 4 bits.
    pub kind: u8,
    /// Offset from the block's page, 12 bits.
    pub offset: u16,
}

impl BaseRelocation {
    /// On-disk size.
    pub const SIZE: usize = 2;

    /// The `IMAGE_REL_BASED_DIR64` entry for the 64-bit field at
    /// `offset` in its page; the offset keeps only its low 12 bits.
    pub fn dir64(offset: u16) -> Self {
        Self {
            kind: IMAGE_REL_BASED_DIR64,
            offset: offset & 0xfff,
        }
    }

    /// Decode an entry.
    pub fn from_u16(v: u16) -> Self {
        Self {
            kind: (v >> 12) as u8,
            offset: v & 0xfff,
        }
    }

    /// Encode an entry; `kind` keeps its low 4 bits, `offset` its low
    /// 12.
    pub fn to_u16(self) -> u16 {
        (u16::from(self.kind & 0xf) << 12) | (self.offset & 0xfff)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_header_round_trips_and_sizes() {
        let h = BaseRelocationBlock {
            virtual_address: 0x3000,
            size_of_block: BaseRelocationBlock::size_for(3).unwrap(),
        };
        assert_eq!(h.size_of_block, 16);
        assert_eq!(h.entry_count(), Some(4));
        assert_eq!(BaseRelocationBlock::size_for(0), Some(8));
        assert_eq!(BaseRelocationBlock::size_for(2), Some(12));
        assert_eq!(
            BaseRelocationBlock::size_for(0x7fff_fffa),
            Some(0xffff_fffc)
        );
        assert_eq!(BaseRelocationBlock::size_for(0x7fff_fffb), None);
        assert_eq!(BaseRelocationBlock::size_for(u32::MAX), None);
        let b = h.to_bytes();
        assert_eq!(b, [0, 0x30, 0, 0, 16, 0, 0, 0]);
        assert_eq!(BaseRelocationBlock::parse(&b), Ok(h));
        let short = BaseRelocationBlock {
            virtual_address: 0,
            size_of_block: 4,
        };
        assert_eq!(short.entry_count(), None);
        assert_eq!(
            BaseRelocationBlock::parse(&b[..7]),
            Err(ParseError::Truncated { need: 8, got: 7 })
        );
    }

    #[test]
    fn entries_pack_type_and_offset() {
        let e = BaseRelocation::dir64(0x0ff8);
        assert_eq!(e.to_u16(), 0xaff8);
        assert_eq!(BaseRelocation::from_u16(0xaff8), e);
        assert_eq!(BaseRelocation::dir64(0x1008).offset, 0x008);
        assert_eq!(
            BaseRelocation::from_u16(0),
            BaseRelocation {
                kind: IMAGE_REL_BASED_ABSOLUTE,
                offset: 0
            }
        );
        let kinds = [
            (IMAGE_REL_BASED_ABSOLUTE, 0),
            (IMAGE_REL_BASED_HIGH, 1),
            (IMAGE_REL_BASED_LOW, 2),
            (IMAGE_REL_BASED_HIGHLOW, 3),
            (IMAGE_REL_BASED_HIGHADJ, 4),
            (IMAGE_REL_BASED_DIR64, 10),
        ];
        for (k, v) in kinds {
            assert_eq!(k, v);
        }
    }
}
