//! The import directory of an image: `IMAGE_IMPORT_DESCRIPTOR` (one
//! 20-byte entry per DLL), the 64-bit import lookup / address table
//! entries, and the hint/name table entries they point at.
//!
//! ```text
//!   IMAGE_IMPORT_DESCRIPTOR                 an all-zero entry ends the table
//!   offset size name
//!     0     4  OriginalFirstThunk (RVA)    import lookup table (ILT)
//!     4     4  TimeDateStamp               0 until bound
//!     8     4  ForwarderChain              0, or -1 when there is none
//!    12     4  Name (RVA)                  the DLL's NUL-terminated name
//!    16     4  FirstThunk (RVA)            import address table (IAT)
//!
//!   ILT / IAT entry, 8 bytes, a zero entry ends each table
//!     bit 63 set:   import by ordinal, bits 15..0
//!     bit 63 clear: bits 30..0 are the RVA of a hint/name entry
//!
//!   hint/name entry
//!     0     2  Hint                        index into the DLL's export
//!                                          name table, a lookup guess
//!     2     n  Name                        NUL-terminated, then a pad
//!                                          byte to an even size
//! ```
//!
//! On disk the IAT starts as a copy of the ILT; the loader overwrites
//! each IAT entry with the function's address.

use crate::error::{ParseError, need};
use crate::le::{put, u16_at, u32_at, until_nul};

/// Bit 63 of an ILT / IAT entry: import by ordinal.
pub const IMAGE_ORDINAL_FLAG64: u64 = 1 << 63;

/// `IMAGE_IMPORT_DESCRIPTOR`, field for field.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ImportDescriptor {
    /// `OriginalFirstThunk` (`Characteristics`).
    pub original_first_thunk: u32,
    /// `TimeDateStamp`.
    pub time_date_stamp: u32,
    /// `ForwarderChain`.
    pub forwarder_chain: u32,
    /// `Name`.
    pub name: u32,
    /// `FirstThunk`.
    pub first_thunk: u32,
}

impl ImportDescriptor {
    /// On-disk size.
    pub const SIZE: usize = 20;

    /// Decode the entry at the start of `b`.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        Ok(Self {
            original_first_thunk: u32_at(b, 0),
            time_date_stamp: u32_at(b, 4),
            forwarder_chain: u32_at(b, 8),
            name: u32_at(b, 12),
            first_thunk: u32_at(b, 16),
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.original_first_thunk.to_le_bytes());
        put(&mut o, 4, &self.time_date_stamp.to_le_bytes());
        put(&mut o, 8, &self.forwarder_chain.to_le_bytes());
        put(&mut o, 12, &self.name.to_le_bytes());
        put(&mut o, 16, &self.first_thunk.to_le_bytes());
        o
    }

    /// Whether this is the all-zero entry that ends the table.
    pub fn is_null(&self) -> bool {
        *self == Self::default()
    }
}

/// One 64-bit import lookup / address table entry, decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportThunk64 {
    /// Import by ordinal.
    Ordinal(u16),
    /// Import by name: the RVA of a hint/name entry (31 bits).
    HintName(u32),
}

impl ImportThunk64 {
    /// On-disk size.
    pub const SIZE: usize = 8;

    /// Decode an entry's value; `None` for the zero entry that ends
    /// the table. An ordinal keeps bits 15..0 and a hint/name RVA bits
    /// 30..0; the bits the specification requires to be zero (62..16
    /// for an ordinal, 62..31 for a name) are dropped unchecked.
    pub fn from_u64(v: u64) -> Option<Self> {
        if v == 0 {
            None
        } else if v & IMAGE_ORDINAL_FLAG64 != 0 {
            Some(Self::Ordinal(v as u16))
        } else {
            Some(Self::HintName((v & 0x7fff_ffff) as u32))
        }
    }

    /// The entry's value. A hint/name RVA keeps only its low 31 bits.
    pub fn to_u64(self) -> u64 {
        match self {
            Self::Ordinal(n) => IMAGE_ORDINAL_FLAG64 | u64::from(n),
            Self::HintName(rva) => u64::from(rva & 0x7fff_ffff),
        }
    }
}

/// One hint/name table entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HintName<'a> {
    /// `Hint`.
    pub hint: u16,
    /// `Name`, without its NUL.
    pub name: &'a [u8],
}

impl<'a> HintName<'a> {
    /// Decode the entry at the start of `b`.
    pub fn parse(b: &'a [u8]) -> Result<Self, ParseError> {
        need(b, 3)?;
        let name = until_nul(&b[2..]).ok_or(ParseError::Unterminated)?;
        Ok(Self {
            hint: u16_at(b, 0),
            name,
        })
    }

    /// The bytes the entry occupies: hint, name, NUL, and a pad byte
    /// when that sum is odd.
    pub fn size(&self) -> usize {
        (2 + self.name.len() + 1 + 1) & !1
    }

    /// Encode at the start of `out`, returning [`size`](Self::size);
    /// `None` when `out` is shorter than that or the name holds a NUL.
    pub fn write(&self, out: &mut [u8]) -> Option<usize> {
        let size = self.size();
        if self.name.contains(&0) {
            return None;
        }
        let o = out.get_mut(..size)?;
        o.fill(0);
        put(o, 0, &self.hint.to_le_bytes());
        put(o, 2, self.name);
        Some(size)
    }
}

#[cfg(test)]
mod tests;
