use core::fmt;

use crate::view::Section;

/// Why unit bytes were refused by [`UnitView::parse`](crate::UnitView::parse).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitError {
    BadMagic,
    BadVersion(u32),
    /// The bytes end before a region the header or a section names.
    Truncated,
    /// The header names an unknown ISA or format, a section count other
    /// than this version's, a tag range with `tag_lo > tag_hi`, an init
    /// function past the end of `functions`, or a name or byte run
    /// outside its pool.
    BadHeader,
    /// A row's index, list or pool reference points past the end of
    /// what it names, or a tag lies outside the unit's tag range.
    BadIndex {
        section: Section,
        row: u32,
    },
    /// A row holds a code no enum variant has, or a flag other than 0
    /// or 1, or a value its row cannot hold (initialiser longer than
    /// its global, loop or relocation outside its function's code).
    BadCode {
        section: Section,
        row: u32,
    },
    /// A row's name is not UTF-8.
    BadUtf8 {
        section: Section,
        row: u32,
    },
}

impl fmt::Display for UnitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UnitError::BadMagic => f.write_str("not a torajs unit (bad magic)"),
            UnitError::BadVersion(v) => write!(f, "unsupported torajs unit version {v}"),
            UnitError::Truncated => f.write_str("torajs unit is truncated"),
            UnitError::BadHeader => f.write_str("torajs unit header is malformed"),
            UnitError::BadIndex { section, row } => {
                write!(f, "{section:?} row {row} points outside the unit")
            }
            UnitError::BadCode { section, row } => {
                write!(f, "{section:?} row {row} holds an invalid value")
            }
            UnitError::BadUtf8 { section, row } => {
                write!(f, "{section:?} row {row} holds a name that is not UTF-8")
            }
        }
    }
}

impl core::error::Error for UnitError {}
