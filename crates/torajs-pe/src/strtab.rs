//! The COFF string table and the 8-byte name fields that point into
//! it.
//!
//! The string table follows the symbol table. Its first four bytes are
//! its total size, those four included; NUL-terminated names follow,
//! so the smallest valid offset of a name is 4. A section name longer
//! than eight bytes is spelled `/<decimal offset>` in the section
//! header; a symbol name longer than eight bytes has four zero bytes
//! then the offset as a `u32`.

use crate::error::{ParseError, need};
use crate::le::{u32_at, until_nul};

/// An 8-byte name field, decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Name<'a> {
    /// The name itself, NUL padding removed (eight bytes long when it
    /// fills the field).
    Short(&'a [u8]),
    /// The offset of the name in the string table.
    Long(u32),
}

impl<'a> Name<'a> {
    /// The name's bytes, looking a [`Long`](Self::Long) one up in
    /// `strings`.
    pub fn resolve(self, strings: &StringTable<'a>) -> Result<&'a [u8], ParseError> {
        match self {
            Self::Short(n) => Ok(n),
            Self::Long(at) => strings.get(at),
        }
    }
}

/// The bytes of a short name field, NUL padding removed.
pub(crate) fn short(field: &[u8; 8]) -> &[u8] {
    until_nul(field).unwrap_or(field)
}

/// A name field holding `name` itself, or `None` when `name` is longer
/// than eight bytes or holds a NUL.
pub(crate) fn short_field(name: &[u8]) -> Option<[u8; 8]> {
    if name.len() > 8 || name.contains(&0) {
        return None;
    }
    let mut f = [0u8; 8];
    f[..name.len()].copy_from_slice(name);
    Some(f)
}

/// A COFF string table: a view over its bytes, the size field
/// included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StringTable<'a> {
    bytes: &'a [u8],
}

impl<'a> StringTable<'a> {
    /// Size of the leading size field, and the smallest name offset.
    pub const SIZE_FIELD: usize = 4;

    /// The table at the start of `b`, as long as its size field says.
    /// A file with no table at all may end right after the symbol
    /// table; pass an empty slice and get an empty table.
    pub fn parse(b: &'a [u8]) -> Result<Self, ParseError> {
        if b.is_empty() {
            return Ok(Self { bytes: &[] });
        }
        need(b, Self::SIZE_FIELD)?;
        let size = (u32_at(b, 0) as usize).max(Self::SIZE_FIELD);
        need(b, size)?;
        Ok(Self { bytes: &b[..size] })
    }

    /// The table's bytes, size field included.
    pub fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// The NUL-terminated name at `offset`, without its NUL.
    pub fn get(&self, offset: u32) -> Result<&'a [u8], ParseError> {
        let at = offset as usize;
        if at < Self::SIZE_FIELD || at >= self.bytes.len() {
            return Err(ParseError::BadStringOffset(offset));
        }
        until_nul(&self.bytes[at..]).ok_or(ParseError::Unterminated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_names_up() {
        let b = b"\x12\0\0\0.text$mn\0abc\0\0\0\0\0trailing";
        let t = StringTable::parse(b).unwrap();
        assert_eq!(t.as_bytes().len(), 18);
        assert_eq!(t.get(4), Ok(&b".text$mn"[..]));
        assert_eq!(t.get(7), Ok(&b"xt$mn"[..]));
        assert_eq!(t.get(13), Ok(&b"abc"[..]));
        assert_eq!(t.get(3), Err(ParseError::BadStringOffset(3)));
        assert_eq!(t.get(18), Err(ParseError::BadStringOffset(18)));
        assert_eq!(Name::Long(13).resolve(&t), Ok(&b"abc"[..]));
        assert_eq!(Name::Short(b"x").resolve(&t), Ok(&b"x"[..]));

        let open = StringTable::parse(b"\x07\0\0\0abc").unwrap();
        assert_eq!(open.get(4), Err(ParseError::Unterminated));
        assert_eq!(
            StringTable::parse(b"\x09\0\0\0abc"),
            Err(ParseError::Truncated { need: 9, got: 7 })
        );
        assert_eq!(
            StringTable::parse(b"").unwrap().get(4),
            Err(ParseError::BadStringOffset(4))
        );
    }

    #[test]
    fn short_fields_round_trip() {
        assert_eq!(short(&short_field(b".text").unwrap()), b".text");
        assert_eq!(short(&short_field(b"12345678").unwrap()), b"12345678");
        assert_eq!(short_field(b"123456789"), None);
        assert_eq!(short_field(b"a\0b"), None);
    }
}
