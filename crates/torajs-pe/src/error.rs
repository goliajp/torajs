//! The error every record's `parse` returns.

use core::fmt;

use crate::optional::IMAGE_NT_OPTIONAL_HDR64_MAGIC;

/// Why a byte slice does not decode as the record asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ParseError {
    /// Shorter than the record's on-disk size (`need` bytes).
    Truncated {
        /// The bytes the record needs.
        need: usize,
        /// The length of the slice given.
        got: usize,
    },
    /// `e_magic` is not [`IMAGE_DOS_SIGNATURE`](crate::IMAGE_DOS_SIGNATURE).
    BadDosMagic,
    /// The four bytes at `e_lfanew` are not
    /// [`PE_SIGNATURE`](crate::PE_SIGNATURE).
    BadPeSignature,
    /// The optional header's magic is not
    /// [`IMAGE_NT_OPTIONAL_HDR64_MAGIC`] (`0x10b` is a PE32 image).
    NotPe32Plus(u16),
    /// A `/<n>` name whose `<n>` is not a decimal number.
    BadLongName,
    /// A string table offset that falls inside the size field or past
    /// the end of the table.
    BadStringOffset(u32),
    /// A string that runs to the end of its table without a NUL.
    Unterminated,
    /// The archive does not start with
    /// [`IMAGE_ARCHIVE_START`](crate::IMAGE_ARCHIVE_START).
    BadArchiveMagic,
    /// An archive member header whose end marker is not
    /// [`IMAGE_ARCHIVE_END`](crate::IMAGE_ARCHIVE_END), or whose size
    /// is not a decimal number.
    BadMemberHeader,
    /// A linker member whose counts do not fit its size.
    BadLinkerMember,
    /// An archive member whose header starts past `u32::MAX`, which
    /// the linker members cannot point at.
    MemberOffsetOverflow,
    /// An import object header whose signatures are not `0` / `0xffff`.
    BadImportObject,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Truncated { need, got } => {
                write!(f, "record needs {need} bytes, got {got}")
            }
            Self::BadDosMagic => write!(f, "not a PE image: no MZ magic"),
            Self::BadPeSignature => write!(f, "not a PE image: no PE signature at e_lfanew"),
            Self::NotPe32Plus(m) => write!(
                f,
                "optional header magic {m:#x} is not PE32+ ({IMAGE_NT_OPTIONAL_HDR64_MAGIC:#x})"
            ),
            Self::BadLongName => write!(f, "long name is not `/` and a decimal offset"),
            Self::BadStringOffset(o) => write!(f, "string table offset {o} is out of range"),
            Self::Unterminated => write!(f, "string has no terminating NUL"),
            Self::BadArchiveMagic => write!(f, "not an archive: no `!<arch>` magic"),
            Self::BadMemberHeader => write!(f, "malformed archive member header"),
            Self::BadLinkerMember => write!(f, "linker member counts exceed its size"),
            Self::MemberOffsetOverflow => write!(f, "archive member starts past 4 GiB"),
            Self::BadImportObject => write!(f, "malformed import object header"),
        }
    }
}

impl core::error::Error for ParseError {}

/// `Err(Truncated)` when `b` is shorter than `need`.
pub(crate) fn need(b: &[u8], need: usize) -> Result<(), ParseError> {
    if b.len() < need {
        return Err(ParseError::Truncated { need, got: b.len() });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Buf {
        b: [u8; 96],
        n: usize,
    }

    impl fmt::Write for Buf {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            let end = self.n + s.len();
            self.b
                .get_mut(self.n..end)
                .ok_or(fmt::Error)?
                .copy_from_slice(s.as_bytes());
            self.n = end;
            Ok(())
        }
    }

    fn shown(e: ParseError) -> Buf {
        let mut b = Buf { b: [0; 96], n: 0 };
        fmt::write(&mut b, format_args!("{e}")).unwrap();
        b
    }

    #[test]
    fn displays_what_was_wrong() {
        let b = shown(ParseError::Truncated { need: 20, got: 19 });
        assert_eq!(&b.b[..b.n], b"record needs 20 bytes, got 19");
        let b = shown(ParseError::NotPe32Plus(0x10b));
        assert_eq!(
            &b.b[..b.n],
            b"optional header magic 0x10b is not PE32+ (0x20b)"
        );
        let e: &dyn core::error::Error = &ParseError::BadDosMagic;
        assert!(e.source().is_none());
    }
}
