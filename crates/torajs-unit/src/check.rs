//! The row checks [`UnitView::parse`] makes once, so the view's
//! accessors can read without them. Every row is read once, in table
//! order, and each of its names, byte runs and lists must start where
//! the previous one of its kind ended.

use core::cell::Cell;

use crate::error::UnitError;
use crate::model::Loop;
use crate::row::{Cursors, Row};
use crate::rows::*;
use crate::rows_reloc::{DataRelocRow, RelocRow};
use crate::view::{Section, UnitView};

/// The sections whose rows are handed out only as another section's
/// lists.
const LIST_TARGETS: [Section; 4] = [
    Section::TypeLists,
    Section::Fields,
    Section::Loops,
    Section::Relocs,
];

fn check<'a, R: Row<'a>>(v: &UnitView<'a>, next: &Cursors) -> Result<(), UnitError> {
    for i in 0..v.count(R::SECTION) {
        let mut r = v.reader(R::SECTION, i);
        r.next = Some(next);
        R::decode(&r).map_err(|bad| r.err(bad))?;
    }
    Ok(())
}

impl UnitView<'_> {
    pub(crate) fn check_rows(&self) -> Result<(), UnitError> {
        if self.count(Section::Judgments) != 0 {
            return Err(UnitError::BadHeader);
        }
        let next = Cursors {
            names: Cell::new(self.name().len() as u32),
            blob: Cell::new(self.target_facts().len() as u32),
            lists: core::array::from_fn(|_| Cell::new(0)),
        };
        let n = &next;
        check::<DepRow>(self, n)?;
        check::<ExportRow>(self, n)?;
        check::<TypeRow>(self, n)?;
        check::<TypeListRow>(self, n)?;
        check::<SignatureRow>(self, n)?;
        check::<ClassRow>(self, n)?;
        check::<FieldRow>(self, n)?;
        check::<MethodRow>(self, n)?;
        check::<AnonLayoutRow>(self, n)?;
        check::<DataRow>(self, n)?;
        check::<StringRow>(self, n)?;
        check::<FnNameRow>(self, n)?;
        check::<FunctionRow>(self, n)?;
        check::<Loop>(self, n)?;
        check::<RelocRow>(self, n)?;
        check::<DataRelocRow>(self, n)?;
        check::<ScanFactRow>(self, n)?;
        self.check_covered(n)?;
        self.check_code_offsets()
    }

    /// The lists cover every row of their targets, and the rows name
    /// every pool byte.
    fn check_covered(&self, next: &Cursors) -> Result<(), UnitError> {
        for s in LIST_TARGETS {
            let at = next.lists[s as usize].get();
            if at as usize != self.count(s) {
                return Err(UnitError::BadOrder {
                    section: s,
                    row: at,
                });
            }
        }
        if next.names.get() as usize != self.names.len()
            || next.blob.get() as usize != self.blob.len()
        {
            return Err(UnitError::BadLayout);
        }
        Ok(())
    }

    /// Every loop and relocation a function lists lies inside its code;
    /// the lists are disjoint, so each row is checked once.
    fn check_code_offsets(&self) -> Result<(), UnitError> {
        for f in self.rows::<FunctionRow>() {
            let len = f.code.len() as u64;
            for (row, l) in f.loops.indices().zip(self.rows_in(f.loops)) {
                if l.end as u64 > len {
                    return Err(bad(Section::Loops, row));
                }
            }
            for (row, r) in f.relocs.indices().zip(self.rows_in(f.relocs)) {
                if r.offset as u64 + r.kind.width() as u64 > len {
                    return Err(bad(Section::Relocs, row));
                }
            }
        }
        Ok(())
    }
}

fn bad(section: Section, row: usize) -> UnitError {
    // a section's row count is a header `u32`
    let row = row as u32;
    UnitError::BadCode { section, row }
}
