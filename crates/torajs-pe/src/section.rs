//! `IMAGE_SECTION_HEADER` — one 40-byte entry of the section table —
//! and the section characteristics flags.
//!
//! ```text
//!   offset size name                  note
//!     0     8  Name                  NUL-padded; in an object a longer
//!                                    name is `/<decimal offset>` into
//!                                    the string table
//!     8     4  VirtualSize           image: size in memory; object: 0
//!    12     4  VirtualAddress        image: RVA; object: 0
//!    16     4  SizeOfRawData         file bytes (FileAlignment
//!                                    multiple in an image)
//!    20     4  PointerToRawData      file offset of the bytes
//!    24     4  PointerToRelocations  object: file offset of the
//!                                    10-byte relocations
//!    28     4  PointerToLinenumbers  deprecated, 0
//!    32     2  NumberOfRelocations   0xffff with LNK_NRELOC_OVFL: the
//!                                    first relocation's
//!                                    VirtualAddress holds the count
//!    34     2  NumberOfLinenumbers   deprecated, 0
//!    36     4  Characteristics       IMAGE_SCN_*
//! ```
//!
//! An object section named `name$suffix` is grouped by the linker
//! into the image section `name`, the pieces ordered by suffix.

use crate::error::{ParseError, need};
use crate::le::{decimal, put, put_decimal, u16_at, u32_at};
use crate::strtab::{Name, short, short_field};

/// Object only: no padding to the next boundary (obsolete).
pub const IMAGE_SCN_TYPE_NO_PAD: u32 = 0x0000_0008;
/// Executable code.
pub const IMAGE_SCN_CNT_CODE: u32 = 0x0000_0020;
/// Initialized data.
pub const IMAGE_SCN_CNT_INITIALIZED_DATA: u32 = 0x0000_0040;
/// Uninitialized data: no file bytes.
pub const IMAGE_SCN_CNT_UNINITIALIZED_DATA: u32 = 0x0000_0080;
/// Reserved.
pub const IMAGE_SCN_LNK_OTHER: u32 = 0x0000_0100;
/// Object only: comments or other information (`.drectve` holds
/// linker options).
pub const IMAGE_SCN_LNK_INFO: u32 = 0x0000_0200;
/// Object only: not part of the image.
pub const IMAGE_SCN_LNK_REMOVE: u32 = 0x0000_0800;
/// Object only: COMDAT data; its section definition record says how
/// duplicates resolve.
pub const IMAGE_SCN_LNK_COMDAT: u32 = 0x0000_1000;
/// Data referenced through the global pointer.
pub const IMAGE_SCN_GPREL: u32 = 0x0000_8000;
/// Object only: align to 1 byte.
pub const IMAGE_SCN_ALIGN_1BYTES: u32 = 0x0010_0000;
/// Object only: align to 2 bytes.
pub const IMAGE_SCN_ALIGN_2BYTES: u32 = 0x0020_0000;
/// Object only: align to 4 bytes.
pub const IMAGE_SCN_ALIGN_4BYTES: u32 = 0x0030_0000;
/// Object only: align to 8 bytes.
pub const IMAGE_SCN_ALIGN_8BYTES: u32 = 0x0040_0000;
/// Object only: align to 16 bytes.
pub const IMAGE_SCN_ALIGN_16BYTES: u32 = 0x0050_0000;
/// Object only: align to 32 bytes.
pub const IMAGE_SCN_ALIGN_32BYTES: u32 = 0x0060_0000;
/// Object only: align to 64 bytes.
pub const IMAGE_SCN_ALIGN_64BYTES: u32 = 0x0070_0000;
/// Object only: align to 128 bytes.
pub const IMAGE_SCN_ALIGN_128BYTES: u32 = 0x0080_0000;
/// Object only: align to 256 bytes.
pub const IMAGE_SCN_ALIGN_256BYTES: u32 = 0x0090_0000;
/// Object only: align to 512 bytes.
pub const IMAGE_SCN_ALIGN_512BYTES: u32 = 0x00a0_0000;
/// Object only: align to 1024 bytes.
pub const IMAGE_SCN_ALIGN_1024BYTES: u32 = 0x00b0_0000;
/// Object only: align to 2048 bytes.
pub const IMAGE_SCN_ALIGN_2048BYTES: u32 = 0x00c0_0000;
/// Object only: align to 4096 bytes.
pub const IMAGE_SCN_ALIGN_4096BYTES: u32 = 0x00d0_0000;
/// Object only: align to 8192 bytes.
pub const IMAGE_SCN_ALIGN_8192BYTES: u32 = 0x00e0_0000;
/// The alignment field of the characteristics.
pub const IMAGE_SCN_ALIGN_MASK: u32 = 0x00f0_0000;
/// More relocations than fit `NumberOfRelocations`.
pub const IMAGE_SCN_LNK_NRELOC_OVFL: u32 = 0x0100_0000;
/// Can be discarded after loading (`.reloc`).
pub const IMAGE_SCN_MEM_DISCARDABLE: u32 = 0x0200_0000;
/// Cannot be cached.
pub const IMAGE_SCN_MEM_NOT_CACHED: u32 = 0x0400_0000;
/// Not pageable.
pub const IMAGE_SCN_MEM_NOT_PAGED: u32 = 0x0800_0000;
/// Can be shared in memory.
pub const IMAGE_SCN_MEM_SHARED: u32 = 0x1000_0000;
/// Can be executed.
pub const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;
/// Can be read.
pub const IMAGE_SCN_MEM_READ: u32 = 0x4000_0000;
/// Can be written.
pub const IMAGE_SCN_MEM_WRITE: u32 = 0x8000_0000;

/// The alignment in bytes the `IMAGE_SCN_ALIGN_*` field of
/// `characteristics` asks for; `None` when the field is 0 (no
/// alignment given) or 15 (unassigned).
pub fn section_alignment(characteristics: u32) -> Option<u32> {
    match (characteristics & IMAGE_SCN_ALIGN_MASK) >> 20 {
        n @ 1..=14 => Some(1 << (n - 1)),
        _ => None,
    }
}

/// The `IMAGE_SCN_ALIGN_*` value asking for `align` bytes, the inverse
/// of [`section_alignment`]; `None` unless `align` is a power of two
/// from 1 to 8192.
pub const fn alignment_characteristics(align: u32) -> Option<u32> {
    if !align.is_power_of_two() || align > 8192 {
        return None;
    }
    Some((align.trailing_zeros() + 1) << 20)
}

/// `IMAGE_SECTION_HEADER`, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SectionHeader {
    /// `Name`, as stored.
    pub name: [u8; 8],
    /// `VirtualSize` (`Misc.VirtualSize`).
    pub virtual_size: u32,
    /// `VirtualAddress`.
    pub virtual_address: u32,
    /// `SizeOfRawData`.
    pub size_of_raw_data: u32,
    /// `PointerToRawData`.
    pub pointer_to_raw_data: u32,
    /// `PointerToRelocations`.
    pub pointer_to_relocations: u32,
    /// `PointerToLinenumbers`.
    pub pointer_to_linenumbers: u32,
    /// `NumberOfRelocations`.
    pub number_of_relocations: u16,
    /// `NumberOfLinenumbers`.
    pub number_of_linenumbers: u16,
    /// `Characteristics`.
    pub characteristics: u32,
}

impl SectionHeader {
    /// On-disk size.
    pub const SIZE: usize = 40;

    /// Decode the header at the start of `b`.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        let mut name = [0u8; 8];
        name.copy_from_slice(&b[..8]);
        Ok(Self {
            name,
            virtual_size: u32_at(b, 8),
            virtual_address: u32_at(b, 12),
            size_of_raw_data: u32_at(b, 16),
            pointer_to_raw_data: u32_at(b, 20),
            pointer_to_relocations: u32_at(b, 24),
            pointer_to_linenumbers: u32_at(b, 28),
            number_of_relocations: u16_at(b, 32),
            number_of_linenumbers: u16_at(b, 34),
            characteristics: u32_at(b, 36),
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.name);
        put(&mut o, 8, &self.virtual_size.to_le_bytes());
        put(&mut o, 12, &self.virtual_address.to_le_bytes());
        put(&mut o, 16, &self.size_of_raw_data.to_le_bytes());
        put(&mut o, 20, &self.pointer_to_raw_data.to_le_bytes());
        put(&mut o, 24, &self.pointer_to_relocations.to_le_bytes());
        put(&mut o, 28, &self.pointer_to_linenumbers.to_le_bytes());
        put(&mut o, 32, &self.number_of_relocations.to_le_bytes());
        put(&mut o, 34, &self.number_of_linenumbers.to_le_bytes());
        put(&mut o, 36, &self.characteristics.to_le_bytes());
        o
    }

    /// The name field decoded: `/<n>` is a string table offset, any
    /// other spelling the name itself. The `//<base64>` spelling some
    /// linkers use for offsets past seven decimal digits is not
    /// supported and gives [`ParseError::BadLongName`].
    pub fn name(&self) -> Result<Name<'_>, ParseError> {
        let s = short(&self.name);
        match s.split_first() {
            Some((b'/', digits)) => decimal(digits)
                .map(Name::Long)
                .ok_or(ParseError::BadLongName),
            _ => Ok(Name::Short(s)),
        }
    }

    /// A name field holding `name` itself; `None` when it is longer
    /// than eight bytes or holds a NUL.
    pub fn short_name(name: &[u8]) -> Option<[u8; 8]> {
        short_field(name)
    }

    /// A name field `/<offset>` pointing into the string table; `None`
    /// when the offset needs more than seven digits.
    pub fn long_name(offset: u32) -> Option<[u8; 8]> {
        let mut f = [0u8; 8];
        f[0] = b'/';
        put_decimal(&mut f[1..], offset)?;
        Some(f)
    }

    /// The alignment the characteristics ask for, see
    /// [`section_alignment`].
    pub fn alignment(&self) -> Option<u32> {
        section_alignment(self.characteristics)
    }
}

#[cfg(test)]
mod tests;
