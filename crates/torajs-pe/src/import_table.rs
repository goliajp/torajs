//! An image's import tables laid out as one block, the way an image
//! writer places them in an `.idata` section: every table the loader
//! reads for imports by name, at offsets computed from the DLL and
//! function names alone.
//!
//! ```text
//!   offset                      contents
//!     0                         IMAGE_IMPORT_DESCRIPTOR per DLL, then a
//!                               zero one
//!   ilt_offset  (8-aligned)     each DLL's import lookup table: one
//!                               entry per function, then a zero entry
//!   iat_offset                  the import address tables, a copy of
//!                               the lookup tables the loader overwrites
//!   hint/name entries           one per function, in table order
//!   DLL names                   NUL-terminated, padded to an even size
//! ```
//!
//! The IAT is contiguous, so the image's IAT data directory is
//! `(rva + iat_offset, iat_size)`. Every hint is 0: the loader then
//! looks each name up by binary search.

use crate::error::{WriteError, prefix};
use crate::import::{HintName, ImportDescriptor, ImportThunk64};
use crate::le::put;

/// One DLL and the functions an image imports from it by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ImportDll<'a> {
    /// The DLL's file name, as the loader searches for it
    /// (`KERNEL32.dll`), without a NUL.
    pub name: &'a [u8],
    /// The function names, without NULs, in the order of their IAT
    /// slots.
    pub symbols: &'a [&'a [u8]],
}

impl<'a> ImportDll<'a> {
    /// DLL `name` and the functions `symbols` imported from it.
    pub const fn new(name: &'a [u8], symbols: &'a [&'a [u8]]) -> Self {
        Self { name, symbols }
    }
}

/// The import tables of `dlls`, laid out as one block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImportTables<'a> {
    dlls: &'a [ImportDll<'a>],
}

impl<'a> ImportTables<'a> {
    /// The tables of `dlls`, in that order.
    pub const fn new(dlls: &'a [ImportDll<'a>]) -> Self {
        Self { dlls }
    }

    /// Size of the import directory itself, the descriptors and the
    /// zero one: the import data directory's `Size`.
    pub fn directory_size(&self) -> usize {
        (self.dlls.len() + 1) * ImportDescriptor::SIZE
    }

    fn thunks(&self) -> usize {
        self.dlls.iter().map(|d| d.symbols.len() + 1).sum()
    }

    /// Offset of the first import lookup table.
    pub fn ilt_offset(&self) -> usize {
        self.directory_size().next_multiple_of(ImportThunk64::SIZE)
    }

    /// Offset of the first import address table.
    pub fn iat_offset(&self) -> usize {
        self.ilt_offset() + self.iat_size()
    }

    /// Size of all the import address tables, their zero entries
    /// included: the IAT data directory's `Size`.
    pub fn iat_size(&self) -> usize {
        self.thunks() * ImportThunk64::SIZE
    }

    /// Offset of the IAT slot of function `symbol` of DLL `dll`, the
    /// 8 bytes the loader stores that function's address in; `None`
    /// when either index is out of range.
    pub fn slot_offset(&self, dll: usize, symbol: usize) -> Option<usize> {
        let d = self.dlls.get(dll)?;
        if symbol >= d.symbols.len() {
            return None;
        }
        let before: usize = self.dlls[..dll].iter().map(|d| d.symbols.len() + 1).sum();
        Some(self.iat_offset() + (before + symbol) * ImportThunk64::SIZE)
    }

    fn hint_names_offset(&self) -> usize {
        self.iat_offset() + self.iat_size()
    }

    fn hint_names_size(&self) -> usize {
        let one = |s: &&[u8]| HintName { hint: 0, name: s }.size();
        self.dlls.iter().flat_map(|d| d.symbols).map(one).sum()
    }

    fn dll_names_offset(&self) -> usize {
        self.hint_names_offset() + self.hint_names_size()
    }

    /// Size of the whole block.
    pub fn size(&self) -> usize {
        let names: usize = self.dlls.iter().map(|d| even(d.name.len() + 1)).sum();
        self.dll_names_offset() + names
    }

    /// Encode the block at the start of `out` for an image that maps
    /// it at `rva`, returning [`size`](Self::size). Fails when `out`
    /// is shorter than that, a name is empty or holds a NUL, or an
    /// address passes `u32::MAX` (a hint/name address, `0x7fff_ffff`).
    pub fn write(&self, out: &mut [u8], rva: u32) -> Result<usize, WriteError> {
        let size = self.size();
        let o = prefix(out, size)?;
        o.fill(0);
        let bad = |n: &[u8]| n.is_empty() || n.contains(&0);
        if self
            .dlls
            .iter()
            .any(|d| bad(d.name) || d.symbols.iter().any(|s| bad(s)))
        {
            return Err(WriteError::BadName);
        }
        let at = |off: usize| {
            let off = u32::try_from(off).map_err(|_| WriteError::Overflow)?;
            off.checked_add(rva).ok_or(WriteError::Overflow)
        };
        let (ilt, iat) = (self.ilt_offset(), self.iat_offset());
        let (mut thunk, mut hint, mut name) =
            (0, self.hint_names_offset(), self.dll_names_offset());
        for (i, d) in self.dlls.iter().enumerate() {
            let desc = ImportDescriptor {
                original_first_thunk: at(ilt + thunk)?,
                time_date_stamp: 0,
                forwarder_chain: 0,
                name: at(name)?,
                first_thunk: at(iat + thunk)?,
            };
            put(o, i * ImportDescriptor::SIZE, &desc.to_bytes());
            put(o, name, d.name);
            name += even(d.name.len() + 1);
            for s in d.symbols {
                let entry = HintName { hint: 0, name: s };
                let to = at(hint)?;
                if to > 0x7fff_ffff {
                    return Err(WriteError::Overflow);
                }
                let value = ImportThunk64::HintName(to).to_u64().to_le_bytes();
                put(o, ilt + thunk, &value);
                put(o, iat + thunk, &value);
                hint += entry.write(&mut o[hint..]).ok_or(WriteError::BadName)?;
                thunk += ImportThunk64::SIZE;
            }
            thunk += ImportThunk64::SIZE;
        }
        Ok(size)
    }
}

fn even(n: usize) -> usize {
    n.next_multiple_of(2)
}

#[cfg(test)]
mod tests;
