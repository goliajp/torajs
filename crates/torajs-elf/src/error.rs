//! The error every record's `parse` returns.

use core::fmt;

use crate::header::{ELFCLASS64, ELFDATA2LSB};

/// Why a byte slice does not decode as the record asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ParseError {
    /// Shorter than the record's on-disk size (`need` bytes).
    Truncated {
        /// The record's on-disk size.
        need: usize,
        /// The length of the slice given.
        got: usize,
    },
    /// `e_ident[0..4]` is not [`ELFMAG`](crate::ELFMAG).
    BadMagic,
    /// `e_ident[EI_CLASS]` is not [`ELFCLASS64`].
    NotClass64(u8),
    /// `e_ident[EI_DATA]` is not [`ELFDATA2LSB`].
    NotLittleEndian(u8),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Truncated { need, got } => {
                write!(f, "record needs {need} bytes, got {got}")
            }
            Self::BadMagic => write!(f, "not an ELF file: no ELF magic"),
            Self::NotClass64(c) => write!(f, "ELF class {c} is not ELFCLASS64 ({ELFCLASS64})"),
            Self::NotLittleEndian(d) => {
                write!(
                    f,
                    "ELF data encoding {d} is not ELFDATA2LSB ({ELFDATA2LSB})"
                )
            }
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
        let b = shown(ParseError::Truncated { need: 24, got: 23 });
        assert_eq!(&b.b[..b.n], b"record needs 24 bytes, got 23");
        let b = shown(ParseError::NotClass64(1));
        assert_eq!(&b.b[..b.n], b"ELF class 1 is not ELFCLASS64 (2)");
        let e: &dyn core::error::Error = &ParseError::BadMagic;
        assert!(e.source().is_none());
    }
}
