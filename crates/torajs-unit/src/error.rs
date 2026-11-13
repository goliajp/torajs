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
    /// than this version's, a tag range ending before it starts, an
    /// init function past the end of `functions`, or a name or byte run
    /// outside its pool.
    BadHeader,
    /// A region does not start where the one before it ends: a
    /// section's rows, the names or the blob; or bytes follow the blob;
    /// or the unit name or target facts are not first in their pool; or
    /// pool bytes are left that no row names.
    BadLayout,
    /// A row's index, list or pool reference points past the end of
    /// what it names, or a tag lies outside the unit's tag range.
    BadIndex {
        section: Section,
        row: u32,
    },
    /// A row holds a code no enum variant has, or a flag other than 0
    /// or 1, or a value its row cannot hold (initialiser longer than
    /// its global, alignment not a power of two, string length that
    /// does not match its bytes, loop or relocation outside its
    /// function's code or its global's initialiser, method flags past
    /// bit 3, field type tag past 255, shown part outside its class's
    /// name).
    BadCode {
        section: Section,
        row: u32,
    },
    /// A row's list, name or byte run does not start where the previous
    /// one of its kind ended; or, with `row` the first row no list
    /// covers, a section's lists leave rows over.
    BadOrder {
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
            UnitError::BadLayout => f.write_str("torajs unit regions are not packed in order"),
            UnitError::BadIndex { section, row } => {
                write!(f, "{section:?} row {row} points outside the unit")
            }
            UnitError::BadCode { section, row } => {
                write!(f, "{section:?} row {row} holds an invalid value")
            }
            UnitError::BadOrder { section, row } => {
                write!(f, "{section:?} row {row} is out of order")
            }
            UnitError::BadUtf8 { section, row } => {
                write!(f, "{section:?} row {row} holds a name that is not UTF-8")
            }
        }
    }
}

impl core::error::Error for UnitError {}
