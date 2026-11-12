//! The read side: [`UnitView`] over the bytes [`Unit::write`]
//! produces.
//!
//! [`Unit::write`]: crate::Unit::write

use crate::error::UnitError;
use crate::model::{Format, Isa};
use crate::row::{Reader, Row, Rows};
use crate::{HEADER_LEN, HEADER_WORDS, MAGIC, VERSION};

/// The sections of a unit, in table order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Deps,
    Exports,
    Types,
    TypeLists,
    Signatures,
    Classes,
    Fields,
    Methods,
    AnonLayouts,
    Data,
    Strings,
    FnNames,
    Functions,
    Loops,
    Relocs,
    ScanFacts,
    /// Reserved for the per-function judgement summaries; always empty.
    Judgments,
}

pub(crate) const SECTION_COUNT: usize = 17;

impl Section {
    pub const ALL: [Section; SECTION_COUNT] = [
        Section::Deps,
        Section::Exports,
        Section::Types,
        Section::TypeLists,
        Section::Signatures,
        Section::Classes,
        Section::Fields,
        Section::Methods,
        Section::AnonLayouts,
        Section::Data,
        Section::Strings,
        Section::FnNames,
        Section::Functions,
        Section::Loops,
        Section::Relocs,
        Section::ScanFacts,
        Section::Judgments,
    ];

    /// Words per row.
    pub(crate) fn width(self) -> usize {
        const WIDTHS: [usize; SECTION_COUNT] = [2, 4, 2, 1, 5, 7, 4, 6, 3, 6, 4, 3, 16, 2, 5, 4, 0];
        WIDTHS[self as usize]
    }
}

/// A view over unit bytes; every accessor is a slice read.
#[derive(Debug, Clone, Copy)]
pub struct UnitView<'a> {
    bytes: &'a [u8],
    isa: Isa,
    format: Format,
    name: &'a str,
    target_facts: &'a [u8],
    source_hash: &'a [u8; 32],
    tag_lo: u32,
    tag_hi: u32,
    init: u32,
    sections: [(usize, usize); SECTION_COUNT],
    pub(crate) names: &'a [u8],
    pub(crate) blob: &'a [u8],
}

fn word(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

/// `bytes[off..off + len]`, or `None` past the end.
fn region(bytes: &[u8], off: u32, len: u32) -> Option<&[u8]> {
    let end = (off as usize).checked_add(len as usize)?;
    bytes.get(off as usize..end)
}

/// Every section's `(rows_off, n_rows)`, each extent inside `bytes`.
fn section_table(bytes: &[u8]) -> Result<[(usize, usize); SECTION_COUNT], UnitError> {
    let table_off = HEADER_LEN;
    if bytes.len() < table_off + SECTION_COUNT * 8 {
        return Err(UnitError::Truncated);
    }
    let mut sections = [(0, 0); SECTION_COUNT];
    for (i, s) in Section::ALL.into_iter().enumerate() {
        let off = word(bytes, table_off + 8 * i);
        let n = word(bytes, table_off + 8 * i + 4);
        let len = (n as u64) * (s.width() as u64) * 4;
        let len = u32::try_from(len).map_err(|_| UnitError::Truncated)?;
        region(bytes, off, len).ok_or(UnitError::Truncated)?;
        sections[i] = (off as usize, n as usize);
    }
    Ok(sections)
}

impl<'a> UnitView<'a> {
    /// Checks the header, every extent and every row, then hands back
    /// the view.
    pub fn parse(bytes: &'a [u8]) -> Result<UnitView<'a>, UnitError> {
        if bytes.len() < HEADER_LEN {
            return Err(UnitError::Truncated);
        }
        if &bytes[..8] != MAGIC {
            return Err(UnitError::BadMagic);
        }
        let f = |i: usize| word(bytes, 8 + 4 * i);
        if f(0) != VERSION {
            return Err(UnitError::BadVersion(f(0)));
        }
        if f(14) as usize != SECTION_COUNT {
            return Err(UnitError::BadHeader);
        }
        let sections = section_table(bytes)?;
        let names = region(bytes, f(10), f(11)).ok_or(UnitError::Truncated)?;
        let blob = region(bytes, f(12), f(13)).ok_or(UnitError::Truncated)?;
        let name = region(names, f(6), f(7)).ok_or(UnitError::BadHeader)?;
        let name = core::str::from_utf8(name).map_err(|_| UnitError::BadHeader)?;
        let target_facts = region(blob, f(8), f(9)).ok_or(UnitError::BadHeader)?;
        let hash_off = 8 + 4 * HEADER_WORDS;
        let source_hash = bytes[hash_off..hash_off + 32].try_into().unwrap();
        let isa = Isa::from_code(f(1)).ok_or(UnitError::BadHeader)?;
        let format = Format::from_code(f(2)).ok_or(UnitError::BadHeader)?;
        let (tag_lo, tag_hi, init) = (f(3), f(4), f(5));
        let view = UnitView {
            bytes,
            isa,
            format,
            name,
            target_facts,
            source_hash,
            tag_lo,
            tag_hi,
            init,
            sections,
            names,
            blob,
        };
        if tag_lo > tag_hi || init as usize >= view.count(Section::Functions) {
            return Err(UnitError::BadHeader);
        }
        view.check_rows()?;
        Ok(view)
    }

    pub fn name(&self) -> &'a str {
        self.name
    }

    pub fn isa(&self) -> Isa {
        self.isa
    }

    pub fn format(&self) -> Format {
        self.format
    }

    pub fn target_facts(&self) -> &'a [u8] {
        self.target_facts
    }

    pub fn source_hash(&self) -> &'a [u8; 32] {
        self.source_hash
    }

    /// `(tag_lo, tag_hi)`, both inclusive.
    pub fn tag_range(&self) -> (u32, u32) {
        (self.tag_lo, self.tag_hi)
    }

    /// The init function, index into the functions.
    pub fn init(&self) -> u32 {
        self.init
    }

    /// The rows of `section`.
    pub fn count(&self, section: Section) -> usize {
        self.sections[section as usize].1
    }

    /// Row `i` of `R`'s section; panics when `i` is past the end.
    pub fn row<R: Row<'a>>(&self, i: usize) -> R {
        assert!(i < self.count(R::SECTION), "row index out of range");
        R::decode(&self.reader(R::SECTION, i)).expect("rows are checked by parse")
    }

    /// Every row of `R`'s section.
    pub fn rows<R: Row<'a>>(&self) -> impl Iterator<Item = R> + '_ {
        (0..self.count(R::SECTION)).map(|i| self.row(i))
    }

    /// The rows a list field names.
    pub fn rows_in<R: Row<'a>>(&self, list: Rows<R>) -> impl Iterator<Item = R> + '_ {
        list.indices().map(|i| self.row(i))
    }

    pub(crate) fn reader(&self, section: Section, i: usize) -> Reader<'_, 'a> {
        let (off, _) = self.sections[section as usize];
        Reader {
            view: self,
            section,
            row: i,
            at: off + i * section.width() * 4,
        }
    }

    pub(crate) fn word(&self, off: usize) -> u32 {
        word(self.bytes, off)
    }

    pub(crate) fn in_tags(&self, tag: u32) -> bool {
        (self.tag_lo..=self.tag_hi).contains(&tag)
    }
}
