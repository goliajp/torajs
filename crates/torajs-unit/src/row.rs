//! Reading one fixed-width row: the [`Row`] trait every section's row
//! type implements, the typed [`Rows`] list a row field holds, and the
//! checked field readers each `decode` is written with.

use core::cell::Cell;
use core::fmt;
use core::marker::PhantomData;
use core::ops::Range;

use crate::NONE;
use crate::error::UnitError;
use crate::view::{SECTION_COUNT, Section, UnitView};

mod sealed {
    pub trait Sealed {}
}
pub(crate) use sealed::Sealed;

/// A row type of one section. `decode` is the single reading of a row:
/// [`UnitView::parse`] runs it on every row once to check the unit, and
/// the view's accessors run it again knowing it succeeds.
pub trait Row<'a>: Sized + Sealed {
    const SECTION: Section;
    #[doc(hidden)]
    fn decode(r: &Reader<'_, 'a>) -> Result<Self, Bad>;
}

/// What is wrong with a row; [`Reader::err`] places it.
#[doc(hidden)]
#[derive(Debug, Clone, Copy)]
pub enum Bad {
    Index,
    Code,
    Order,
    Utf8,
}

/// A run of consecutive rows of `R`'s section, as a list field names
/// it; read it with [`UnitView::rows_in`].
pub struct Rows<R> {
    start: u32,
    count: u32,
    row: PhantomData<fn() -> R>,
}

impl<R> Rows<R> {
    pub fn len(&self) -> usize {
        self.count as usize
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub(crate) fn indices(&self) -> Range<usize> {
        self.start as usize..self.start as usize + self.count as usize
    }
}

impl<R> Clone for Rows<R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for Rows<R> {}

impl<R> PartialEq for Rows<R> {
    fn eq(&self, other: &Self) -> bool {
        (self.start, self.count) == (other.start, other.count)
    }
}

impl<R> Eq for Rows<R> {}

impl<R> fmt::Debug for Rows<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Rows({}..+{})", self.start, self.count)
    }
}

/// The words of one row, read with the checks their field kind needs.
#[doc(hidden)]
#[derive(Debug)]
pub struct Reader<'v, 'a> {
    pub(crate) view: &'v UnitView<'a>,
    pub(crate) section: Section,
    pub(crate) row: usize,
    /// The row's byte offset.
    pub(crate) at: usize,
    /// Set while `parse` checks the rows.
    pub(crate) next: Option<&'v Cursors>,
}

/// Where the next name, byte run and list into each section must
/// start, while `parse` reads the rows in table order.
#[derive(Debug)]
pub(crate) struct Cursors {
    pub(crate) names: Cell<u32>,
    pub(crate) blob: Cell<u32>,
    pub(crate) lists: [Cell<u32>; SECTION_COUNT],
}

/// Takes `off..off + len` off the front of what `at` has left; the run
/// is already known to lie inside a region, so the sum fits a `u32`.
fn take(at: Option<&Cell<u32>>, off: u32, len: u32) -> Result<(), Bad> {
    if let Some(at) = at {
        if off != at.get() {
            return Err(Bad::Order);
        }
        at.set(off + len);
    }
    Ok(())
}

impl<'a> Reader<'_, 'a> {
    pub(crate) fn u(&self, i: usize) -> u32 {
        self.view.word(self.at + 4 * i)
    }

    /// A name `{ off, len }` at words `i, i + 1`.
    pub(crate) fn name(&self, i: usize) -> Result<&'a str, Bad> {
        let names: &'a [u8] = self.view.names;
        let (off, len) = (self.u(i), self.u(i + 1));
        let bytes = run(names, off, len)?;
        take(self.next.map(|c| &c.names), off, len)?;
        core::str::from_utf8(bytes).map_err(|_| Bad::Utf8)
    }

    /// A byte run `{ off, len }` into the blob at words `i, i + 1`.
    pub(crate) fn bytes(&self, i: usize) -> Result<&'a [u8], Bad> {
        let blob: &'a [u8] = self.view.blob;
        let (off, len) = (self.u(i), self.u(i + 1));
        let bytes = run(blob, off, len)?;
        take(self.next.map(|c| &c.blob), off, len)?;
        Ok(bytes)
    }

    /// An index into `of` at word `i`.
    pub(crate) fn index(&self, i: usize, of: Section) -> Result<u32, Bad> {
        let n = self.u(i);
        if (n as usize) < self.view.count(of) {
            Ok(n)
        } else {
            Err(Bad::Index)
        }
    }

    /// An index into `of` at word `i`, or [`NONE`].
    pub(crate) fn opt_index(&self, i: usize, of: Section) -> Result<Option<u32>, Bad> {
        match self.u(i) {
            NONE => Ok(None),
            _ => self.index(i, of).map(Some),
        }
    }

    /// A list `{ start, count }` of `R`'s rows at words `i, i + 1`.
    pub(crate) fn list<R: Row<'a>>(&self, i: usize) -> Result<Rows<R>, Bad> {
        let (start, count) = (self.u(i), self.u(i + 1));
        let end = start as u64 + count as u64;
        if end > self.view.count(R::SECTION) as u64 {
            return Err(Bad::Index);
        }
        let next = self.next.map(|c| &c.lists[R::SECTION as usize]);
        take(next, start, count)?;
        Ok(Rows {
            start,
            count,
            row: PhantomData,
        })
    }

    pub(crate) fn flag(&self, i: usize) -> Result<bool, Bad> {
        match self.u(i) {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Bad::Code),
        }
    }

    /// A tag at word `i`, inside the unit's tag range.
    pub(crate) fn tag(&self, i: usize) -> Result<u32, Bad> {
        let t = self.u(i);
        if self.view.in_tags(t) {
            Ok(t)
        } else {
            Err(Bad::Index)
        }
    }

    pub(crate) fn err(&self, bad: Bad) -> UnitError {
        // a section's row count is a header `u32`
        let row = self.row as u32;
        let section = self.section;
        match bad {
            Bad::Index => UnitError::BadIndex { section, row },
            Bad::Code => UnitError::BadCode { section, row },
            Bad::Order => UnitError::BadOrder { section, row },
            Bad::Utf8 => UnitError::BadUtf8 { section, row },
        }
    }
}

fn run(pool: &[u8], off: u32, len: u32) -> Result<&[u8], Bad> {
    let end = (off as usize).checked_add(len as usize).ok_or(Bad::Index)?;
    pool.get(off as usize..end).ok_or(Bad::Index)
}
