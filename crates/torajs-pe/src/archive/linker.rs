//! The two linker members of a COFF archive: symbol → member indexes.
//!
//! ```text
//!   first linker member (big-endian numbers)
//!     4        Number of Symbols  n
//!     4 × n    Offsets            file offset of each symbol's member
//!     ...      String Table       n NUL-terminated names, in the
//!                                 order of Offsets
//!
//!   second linker member (little-endian numbers)
//!     4        Number of Members  m
//!     4 × m    Offsets            file offset of each member, ascending
//!     4        Number of Symbols  n
//!     2 × n    Indices            1-based index into Offsets
//!     ...      String Table       n names, sorted lexically
//! ```

use crate::error::ParseError;
use crate::le::{u16_at, u32_at};

/// Checks that `strings` holds `count` NUL-terminated names.
fn holds_names(strings: &[u8], count: u32) -> Result<(), ParseError> {
    let nuls = strings.iter().filter(|&&c| c == 0).count();
    if (nuls as u64) < u64::from(count) {
        return Err(ParseError::BadLinkerMember);
    }
    Ok(())
}

/// `count` × `width` bytes at `at` in `b`, or `BadLinkerMember`.
fn table(b: &[u8], at: usize, count: u32, width: usize) -> Result<&[u8], ParseError> {
    let len = (count as usize)
        .checked_mul(width)
        .ok_or(ParseError::BadLinkerMember)?;
    b.get(at..)
        .and_then(|r| r.get(..len))
        .ok_or(ParseError::BadLinkerMember)
}

fn count_at(b: &[u8], at: usize, big_endian: bool) -> Result<u32, ParseError> {
    let w = b.get(at..at + 4).ok_or(ParseError::BadLinkerMember)?;
    let w = [w[0], w[1], w[2], w[3]];
    Ok(if big_endian {
        u32::from_be_bytes(w)
    } else {
        u32::from_le_bytes(w)
    })
}

/// The first linker member's data, checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FirstLinkerMember<'a> {
    offsets: &'a [u8],
    strings: &'a [u8],
}

impl<'a> FirstLinkerMember<'a> {
    /// Check the member's `data` against its counts.
    pub fn parse(data: &'a [u8]) -> Result<Self, ParseError> {
        let n = count_at(data, 0, true)?;
        let offsets = table(data, 4, n, 4)?;
        let strings = &data[4 + offsets.len()..];
        holds_names(strings, n)?;
        Ok(Self { offsets, strings })
    }

    /// The number of symbols.
    pub fn len(&self) -> usize {
        self.offsets.len() / 4
    }

    /// Whether there are no symbols.
    pub fn is_empty(&self) -> bool {
        self.offsets.is_empty()
    }

    /// Each symbol's name and the file offset of its member's header.
    pub fn symbols(&self) -> LinkerSymbols<'a> {
        LinkerSymbols {
            table: self.offsets,
            strings: self.strings,
            wide: true,
        }
    }
}

/// The second linker member's data, checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SecondLinkerMember<'a> {
    offsets: &'a [u8],
    indices: &'a [u8],
    strings: &'a [u8],
}

impl<'a> SecondLinkerMember<'a> {
    /// Check the member's `data` against its counts.
    pub fn parse(data: &'a [u8]) -> Result<Self, ParseError> {
        let m = count_at(data, 0, false)?;
        let offsets = table(data, 4, m, 4)?;
        let at = 4 + offsets.len();
        let n = count_at(data, at, false)?;
        let indices = table(data, at + 4, n, 2)?;
        let strings = &data[at + 4 + indices.len()..];
        holds_names(strings, n)?;
        Ok(Self {
            offsets,
            indices,
            strings,
        })
    }

    /// The number of members.
    pub fn member_count(&self) -> usize {
        self.offsets.len() / 4
    }

    /// The file offset of the header of member `index` (1-based, as
    /// the symbols give it); `None` when out of range.
    pub fn member_offset(&self, index: u16) -> Option<u32> {
        let i = usize::from(index).checked_sub(1)?;
        (i < self.member_count()).then(|| u32_at(self.offsets, 4 * i))
    }

    /// The number of symbols.
    pub fn len(&self) -> usize {
        self.indices.len() / 2
    }

    /// Whether there are no symbols.
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Each symbol's name and its member's 1-based index, in name
    /// order; see [`member_offset`](Self::member_offset).
    pub fn symbols(&self) -> LinkerSymbols<'a> {
        LinkerSymbols {
            table: self.indices,
            strings: self.strings,
            wide: false,
        }
    }
}

/// The symbols of a linker member: `(name, value)`, the value a file
/// offset (first member) or a 1-based member index (second member).
#[derive(Debug, Clone)]
pub struct LinkerSymbols<'a> {
    table: &'a [u8],
    strings: &'a [u8],
    wide: bool,
}

impl<'a> Iterator for LinkerSymbols<'a> {
    type Item = (&'a [u8], u32);

    fn next(&mut self) -> Option<Self::Item> {
        let width = if self.wide { 4 } else { 2 };
        if self.table.len() < width {
            return None;
        }
        let value = if self.wide {
            u32::from_be_bytes([self.table[0], self.table[1], self.table[2], self.table[3]])
        } else {
            u32::from(u16_at(self.table, 0))
        };
        self.table = &self.table[width..];
        // parse checked one NUL per entry
        let len = self.strings.iter().position(|&c| c == 0)?;
        let name = &self.strings[..len];
        self.strings = &self.strings[len + 1..];
        Some((name, value))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.table.len() / if self.wide { 4 } else { 2 };
        (n, Some(n))
    }
}

impl ExactSizeIterator for LinkerSymbols<'_> {}

impl core::iter::FusedIterator for LinkerSymbols<'_> {}
