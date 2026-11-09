//! `IMAGE_SYMBOL` — one 18-byte COFF symbol table record — with the
//! special section numbers, the type values and the storage classes.
//!
//! ```text
//!   offset size name                note
//!     0     8  Name                NUL-padded, or four zero bytes and
//!                                  a string table offset
//!     8     4  Value               offset in the section (or the
//!                                  size of a common symbol)
//!    12     2  SectionNumber       1-based, or IMAGE_SYM_UNDEFINED /
//!                                  ABSOLUTE / DEBUG (signed)
//!    14     2  Type                0x20 for a function, else 0
//!    16     1  StorageClass        IMAGE_SYM_CLASS_*
//!    17     1  NumberOfAuxSymbols  18-byte auxiliary records that
//!                                  follow and count as symbol indices
//! ```
//!
//! An undefined `IMAGE_SYM_CLASS_EXTERNAL` symbol with a nonzero value
//! is a common symbol of that size.

use crate::error::{ParseError, need};
use crate::le::{put, u16_at, u32_at};
use crate::strtab::{Name, short, short_field};

/// `SectionNumber`: not defined here (external, or common when the
/// value is nonzero).
pub const IMAGE_SYM_UNDEFINED: i16 = 0;
/// `SectionNumber`: an absolute value, not an address.
pub const IMAGE_SYM_ABSOLUTE: i16 = -1;
/// `SectionNumber`: debugging information only.
pub const IMAGE_SYM_DEBUG: i16 = -2;

/// `Type` base type: none.
pub const IMAGE_SYM_TYPE_NULL: u16 = 0;
/// `Type` complex type: not derived.
pub const IMAGE_SYM_DTYPE_NULL: u16 = 0;
/// `Type` complex type: a pointer to the base type.
pub const IMAGE_SYM_DTYPE_POINTER: u16 = 1;
/// `Type` complex type: a function returning the base type.
pub const IMAGE_SYM_DTYPE_FUNCTION: u16 = 2;
/// `Type` complex type: an array of the base type.
pub const IMAGE_SYM_DTYPE_ARRAY: u16 = 3;
/// The shift of the complex type within `Type`.
pub const N_BTSHFT: u16 = 4;

/// End of a function, for debugging.
pub const IMAGE_SYM_CLASS_END_OF_FUNCTION: u8 = 0xff;
/// No storage class.
pub const IMAGE_SYM_CLASS_NULL: u8 = 0;
/// Automatic (stack) variable.
pub const IMAGE_SYM_CLASS_AUTOMATIC: u8 = 1;
/// External symbol: defined when the section number is nonzero.
pub const IMAGE_SYM_CLASS_EXTERNAL: u8 = 2;
/// Static: an offset in its section; a section symbol when the value
/// is 0 (it then carries a section definition record).
pub const IMAGE_SYM_CLASS_STATIC: u8 = 3;
/// Register variable.
pub const IMAGE_SYM_CLASS_REGISTER: u8 = 4;
/// Defined externally.
pub const IMAGE_SYM_CLASS_EXTERNAL_DEF: u8 = 5;
/// Code label.
pub const IMAGE_SYM_CLASS_LABEL: u8 = 6;
/// Reference to an undefined code label.
pub const IMAGE_SYM_CLASS_UNDEFINED_LABEL: u8 = 7;
/// Structure member.
pub const IMAGE_SYM_CLASS_MEMBER_OF_STRUCT: u8 = 8;
/// Formal function argument.
pub const IMAGE_SYM_CLASS_ARGUMENT: u8 = 9;
/// Structure tag.
pub const IMAGE_SYM_CLASS_STRUCT_TAG: u8 = 10;
/// Union member.
pub const IMAGE_SYM_CLASS_MEMBER_OF_UNION: u8 = 11;
/// Union tag.
pub const IMAGE_SYM_CLASS_UNION_TAG: u8 = 12;
/// Typedef.
pub const IMAGE_SYM_CLASS_TYPE_DEFINITION: u8 = 13;
/// Static data declaration.
pub const IMAGE_SYM_CLASS_UNDEFINED_STATIC: u8 = 14;
/// Enumeration tag.
pub const IMAGE_SYM_CLASS_ENUM_TAG: u8 = 15;
/// Enumeration member.
pub const IMAGE_SYM_CLASS_MEMBER_OF_ENUM: u8 = 16;
/// Register parameter.
pub const IMAGE_SYM_CLASS_REGISTER_PARAM: u8 = 17;
/// Bit-field.
pub const IMAGE_SYM_CLASS_BIT_FIELD: u8 = 18;
/// `.bb` / `.eb`: beginning and end of a block.
pub const IMAGE_SYM_CLASS_BLOCK: u8 = 100;
/// `.bf` / `.ef` / `.lf`: function extent.
pub const IMAGE_SYM_CLASS_FUNCTION: u8 = 101;
/// End of structure.
pub const IMAGE_SYM_CLASS_END_OF_STRUCT: u8 = 102;
/// The source file; file name auxiliary records follow.
pub const IMAGE_SYM_CLASS_FILE: u8 = 103;
/// A section definition (Microsoft tools use STATIC instead).
pub const IMAGE_SYM_CLASS_SECTION: u8 = 104;
/// Weak external; a weak external record follows.
pub const IMAGE_SYM_CLASS_WEAK_EXTERNAL: u8 = 105;
/// A CLR token.
pub const IMAGE_SYM_CLASS_CLR_TOKEN: u8 = 107;

/// `IMAGE_SYMBOL`, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CoffSymbol {
    /// `Name` (`N.ShortName` or `N.Name.Short` / `N.Name.Long`), as
    /// stored.
    pub name: [u8; 8],
    /// `Value`.
    pub value: u32,
    /// `SectionNumber`.
    pub section_number: i16,
    /// `Type`.
    pub kind: u16,
    /// `StorageClass`.
    pub storage_class: u8,
    /// `NumberOfAuxSymbols`.
    pub number_of_aux_symbols: u8,
}

impl CoffSymbol {
    /// On-disk size, also the size of every auxiliary record.
    pub const SIZE: usize = 18;

    /// Decode the record at the start of `b`.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        let mut name = [0u8; 8];
        name.copy_from_slice(&b[..8]);
        Ok(Self {
            name,
            value: u32_at(b, 8),
            section_number: u16_at(b, 12) as i16,
            kind: u16_at(b, 14),
            storage_class: b[16],
            number_of_aux_symbols: b[17],
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.name);
        put(&mut o, 8, &self.value.to_le_bytes());
        put(&mut o, 12, &self.section_number.to_le_bytes());
        put(&mut o, 14, &self.kind.to_le_bytes());
        o[16] = self.storage_class;
        o[17] = self.number_of_aux_symbols;
        o
    }

    /// The name field decoded: four zero bytes mean a string table
    /// offset in the other four.
    pub fn name(&self) -> Name<'_> {
        if self.name[..4] == [0; 4] {
            Name::Long(u32_at(&self.name, 4))
        } else {
            Name::Short(short(&self.name))
        }
    }

    /// A name field holding `name` itself; `None` when it is empty,
    /// longer than eight bytes, or holds a NUL.
    pub fn short_name(name: &[u8]) -> Option<[u8; 8]> {
        if name.is_empty() {
            return None;
        }
        short_field(name)
    }

    /// A name field pointing at `offset` in the string table.
    pub fn long_name(offset: u32) -> [u8; 8] {
        let mut f = [0u8; 8];
        put(&mut f, 4, &offset.to_le_bytes());
        f
    }

    /// Whether `Type` marks a function.
    pub fn is_function(&self) -> bool {
        (self.kind >> N_BTSHFT) & 0x3 == IMAGE_SYM_DTYPE_FUNCTION
    }

    /// Whether this is an undefined external with a nonzero value: a
    /// common symbol whose value is its size.
    pub fn is_common(&self) -> bool {
        self.storage_class == IMAGE_SYM_CLASS_EXTERNAL
            && self.section_number == IMAGE_SYM_UNDEFINED
            && self.value != 0
    }
}

#[cfg(test)]
mod tests;
