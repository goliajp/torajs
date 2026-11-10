//! The error every record's `parse` returns, and the one the image
//! writers return.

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

/// Why an image writer ([`write_headers`](crate::write_headers),
/// [`ImportTables::write`](crate::ImportTables::write)) wrote nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum WriteError {
    /// The output is shorter than what is written (`need` bytes).
    BufferTooShort {
        /// The bytes written.
        need: usize,
        /// The length of the output given.
        got: usize,
    },
    /// The file header's `SizeOfOptionalHeader` is not the optional
    /// header's size.
    OptionalHeaderSize {
        /// `SizeOfOptionalHeader`.
        declared: u16,
        /// The optional header's size.
        actual: usize,
    },
    /// The file header's `NumberOfSections` is not the number of
    /// section headers.
    SectionCount {
        /// `NumberOfSections`.
        declared: u16,
        /// The section headers given.
        actual: usize,
    },
    /// A name is empty or holds a NUL.
    BadName,
    /// An address or size passes what its field holds.
    Overflow,
    /// An unwind code whose operand has no encoding, or that is out of
    /// prolog order or past its end.
    BadUnwindCode,
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::BufferTooShort { need, got } => {
                write!(f, "output needs {need} bytes, got {got}")
            }
            Self::OptionalHeaderSize { declared, actual } => write!(
                f,
                "SizeOfOptionalHeader is {declared}, the optional header {actual} bytes"
            ),
            Self::SectionCount { declared, actual } => write!(
                f,
                "NumberOfSections is {declared}, {actual} section headers given"
            ),
            Self::BadName => write!(f, "a name is empty or holds a NUL"),
            Self::Overflow => write!(f, "an address or size passes its field"),
            Self::BadUnwindCode => write!(f, "an unwind code has no encoding"),
        }
    }
}

impl core::error::Error for WriteError {}

/// The first `need` bytes of `out`, `Err(BufferTooShort)` when it is
/// shorter.
pub(crate) fn prefix(out: &mut [u8], need: usize) -> Result<&mut [u8], WriteError> {
    let got = out.len();
    out.get_mut(..need)
        .ok_or(WriteError::BufferTooShort { need, got })
}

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

    #[test]
    fn write_errors_display_what_disagreed() {
        let mut b = Buf { b: [0; 96], n: 0 };
        let e = WriteError::BufferTooShort { need: 24, got: 23 };
        fmt::write(&mut b, format_args!("{e}")).unwrap();
        assert_eq!(&b.b[..b.n], b"output needs 24 bytes, got 23");
        let mut b = Buf { b: [0; 96], n: 0 };
        let e = WriteError::SectionCount {
            declared: 2,
            actual: 1,
        };
        fmt::write(&mut b, format_args!("{e}")).unwrap();
        assert_eq!(
            &b.b[..b.n],
            b"NumberOfSections is 2, 1 section headers given"
        );
        let e: &dyn core::error::Error = &WriteError::BadName;
        assert!(e.source().is_none());
    }
}
