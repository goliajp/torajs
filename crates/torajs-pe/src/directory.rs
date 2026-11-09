//! `IMAGE_DATA_DIRECTORY` — the 8-byte (RVA, size) pairs at the end of
//! the optional header — and the index of each table among them.

use crate::error::{ParseError, need};
use crate::le::{put, u32_at};

/// Export table (`.edata`).
pub const IMAGE_DIRECTORY_ENTRY_EXPORT: usize = 0;
/// Import directory table (`.idata`).
pub const IMAGE_DIRECTORY_ENTRY_IMPORT: usize = 1;
/// Resource table (`.rsrc`).
pub const IMAGE_DIRECTORY_ENTRY_RESOURCE: usize = 2;
/// Exception table (`.pdata`): x64 unwind function entries.
pub const IMAGE_DIRECTORY_ENTRY_EXCEPTION: usize = 3;
/// Attribute certificate table; its first field is a file offset, not
/// an RVA.
pub const IMAGE_DIRECTORY_ENTRY_SECURITY: usize = 4;
/// Base relocation table (`.reloc`).
pub const IMAGE_DIRECTORY_ENTRY_BASERELOC: usize = 5;
/// Debug directory (`.debug`).
pub const IMAGE_DIRECTORY_ENTRY_DEBUG: usize = 6;
/// Reserved, must be zero.
pub const IMAGE_DIRECTORY_ENTRY_ARCHITECTURE: usize = 7;
/// Global pointer register value; size must be zero.
pub const IMAGE_DIRECTORY_ENTRY_GLOBALPTR: usize = 8;
/// Thread-local storage directory (`.tls`).
pub const IMAGE_DIRECTORY_ENTRY_TLS: usize = 9;
/// Load configuration directory.
pub const IMAGE_DIRECTORY_ENTRY_LOAD_CONFIG: usize = 10;
/// Bound import table.
pub const IMAGE_DIRECTORY_ENTRY_BOUND_IMPORT: usize = 11;
/// Import address table.
pub const IMAGE_DIRECTORY_ENTRY_IAT: usize = 12;
/// Delay-load import descriptors.
pub const IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT: usize = 13;
/// CLR runtime header (`.cormeta`).
pub const IMAGE_DIRECTORY_ENTRY_COM_DESCRIPTOR: usize = 14;
/// The number of data directories; the sixteenth (index 15) is
/// reserved and must be zero.
pub const IMAGE_NUMBEROF_DIRECTORY_ENTRIES: usize = 16;

/// `IMAGE_DATA_DIRECTORY`, field for field.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct DataDirectory {
    /// `VirtualAddress`: RVA of the table (a file offset for
    /// [`IMAGE_DIRECTORY_ENTRY_SECURITY`]); 0 when absent.
    pub virtual_address: u32,
    /// `Size` in bytes.
    pub size: u32,
}

impl DataDirectory {
    /// On-disk size.
    pub const SIZE: usize = 8;

    /// Decode the entry at the start of `b`.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        Ok(Self {
            virtual_address: u32_at(b, 0),
            size: u32_at(b, 4),
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.virtual_address.to_le_bytes());
        put(&mut o, 4, &self.size.to_le_bytes());
        o
    }

    /// Whether the table is absent (both fields zero).
    pub fn is_empty(&self) -> bool {
        self.virtual_address == 0 && self.size == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let d = DataDirectory {
            virtual_address: 0x3000,
            size: 0x28,
        };
        assert_eq!(DataDirectory::parse(&d.to_bytes()), Ok(d));
        assert!(!d.is_empty());
        assert!(DataDirectory::default().is_empty());
        assert_eq!(
            DataDirectory::parse(&[0; 7]),
            Err(ParseError::Truncated { need: 8, got: 7 })
        );
    }

    #[test]
    fn indices_follow_the_specification() {
        let order = [
            IMAGE_DIRECTORY_ENTRY_EXPORT,
            IMAGE_DIRECTORY_ENTRY_IMPORT,
            IMAGE_DIRECTORY_ENTRY_RESOURCE,
            IMAGE_DIRECTORY_ENTRY_EXCEPTION,
            IMAGE_DIRECTORY_ENTRY_SECURITY,
            IMAGE_DIRECTORY_ENTRY_BASERELOC,
            IMAGE_DIRECTORY_ENTRY_DEBUG,
            IMAGE_DIRECTORY_ENTRY_ARCHITECTURE,
            IMAGE_DIRECTORY_ENTRY_GLOBALPTR,
            IMAGE_DIRECTORY_ENTRY_TLS,
            IMAGE_DIRECTORY_ENTRY_LOAD_CONFIG,
            IMAGE_DIRECTORY_ENTRY_BOUND_IMPORT,
            IMAGE_DIRECTORY_ENTRY_IAT,
            IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT,
            IMAGE_DIRECTORY_ENTRY_COM_DESCRIPTOR,
        ];
        for (i, d) in order.iter().enumerate() {
            assert_eq!(i, *d);
        }
        assert_eq!(order.len() + 1, IMAGE_NUMBEROF_DIRECTORY_ENTRIES);
    }
}
