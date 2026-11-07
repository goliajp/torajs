//! `IMPORT_OBJECT_HEADER` — the 20-byte header of a short import
//! object, the member form an import library uses for each export.
//!
//! ```text
//!   offset size name           note
//!     0     2  Sig1           0 (IMAGE_FILE_MACHINE_UNKNOWN)
//!     2     2  Sig2           0xffff
//!     4     2  Version        0
//!     6     2  Machine        IMAGE_FILE_MACHINE_*
//!     8     4  TimeDateStamp
//!    12     4  SizeOfData     the two names that follow
//!    16     2  Ordinal / Hint
//!    18     2  Type : 2       IMPORT_OBJECT_CODE / DATA / CONST
//!               NameType : 3  IMPORT_OBJECT_ORDINAL / NAME / ...
//!               Reserved : 11
//!    20        the import name, NUL; the DLL name, NUL
//! ```
//!
//! A `/bigobj` object (`ANON_OBJECT_HEADER_BIGOBJ`) starts with the
//! same two signatures and a `Version` of 2.

use crate::error::{ParseError, need};
use crate::le::{put, u16_at, u32_at};

/// `Sig2` of an import object.
pub const IMPORT_OBJECT_HDR_SIG2: u16 = 0xffff;

/// `Type`: executable code, reached through a thunk.
pub const IMPORT_OBJECT_CODE: u8 = 0;
/// `Type`: data.
pub const IMPORT_OBJECT_DATA: u8 = 1;
/// `Type`: a constant (`CONST` in a `.def` file).
pub const IMPORT_OBJECT_CONST: u8 = 2;

/// `NameType`: import by ordinal.
pub const IMPORT_OBJECT_ORDINAL: u8 = 0;
/// `NameType`: the import name is the public symbol name.
pub const IMPORT_OBJECT_NAME: u8 = 1;
/// `NameType`: the public name without a leading `?`, `@` or `_`.
pub const IMPORT_OBJECT_NAME_NOPREFIX: u8 = 2;
/// `NameType`: as NOPREFIX, also cut at the first `@`.
pub const IMPORT_OBJECT_NAME_UNDECORATE: u8 = 3;
/// `NameType`: the export name follows the DLL name.
pub const IMPORT_OBJECT_NAME_EXPORTAS: u8 = 4;

/// `IMPORT_OBJECT_HEADER`, field for field (the two signatures are
/// checked, not stored).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImportObjectHeader {
    /// `Version`.
    pub version: u16,
    /// `Machine`.
    pub machine: u16,
    /// `TimeDateStamp`.
    pub time_date_stamp: u32,
    /// `SizeOfData`.
    pub size_of_data: u32,
    /// `Ordinal` or `Hint`.
    pub ordinal_or_hint: u16,
    /// The `Type`, `NameType` and `Reserved` bit fields.
    pub flags: u16,
}

impl ImportObjectHeader {
    /// On-disk size.
    pub const SIZE: usize = 20;

    /// Whether `b` starts with the two signatures of an import object
    /// (or of a `/bigobj` object; tell them apart by `Version`).
    pub fn has_signature(b: &[u8]) -> bool {
        b.len() >= 4 && u16_at(b, 0) == 0 && u16_at(b, 2) == IMPORT_OBJECT_HDR_SIG2
    }

    /// Decode the header at the start of `b`, checking the signatures.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        if !Self::has_signature(b) {
            return Err(ParseError::BadImportObject);
        }
        Ok(Self {
            version: u16_at(b, 4),
            machine: u16_at(b, 6),
            time_date_stamp: u32_at(b, 8),
            size_of_data: u32_at(b, 12),
            ordinal_or_hint: u16_at(b, 16),
            flags: u16_at(b, 18),
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 2, &IMPORT_OBJECT_HDR_SIG2.to_le_bytes());
        put(&mut o, 4, &self.version.to_le_bytes());
        put(&mut o, 6, &self.machine.to_le_bytes());
        put(&mut o, 8, &self.time_date_stamp.to_le_bytes());
        put(&mut o, 12, &self.size_of_data.to_le_bytes());
        put(&mut o, 16, &self.ordinal_or_hint.to_le_bytes());
        put(&mut o, 18, &self.flags.to_le_bytes());
        o
    }

    /// `Type`: `IMPORT_OBJECT_CODE` / `DATA` / `CONST`.
    pub fn kind(&self) -> u8 {
        (self.flags & 0x3) as u8
    }

    /// `NameType`: `IMPORT_OBJECT_ORDINAL` / `NAME` / ....
    pub fn name_type(&self) -> u8 {
        ((self.flags >> 2) & 0x7) as u8
    }

    /// The bit fields for `kind` and `name_type`, reserved bits zero.
    pub fn flags_of(kind: u8, name_type: u8) -> u16 {
        u16::from(kind & 0x3) | (u16::from(name_type & 0x7) << 2)
    }
}
