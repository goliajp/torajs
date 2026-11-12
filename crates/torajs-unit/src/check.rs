//! The row checks [`UnitView::parse`] makes once, so the view's
//! accessors can read without them.

use crate::error::UnitError;
use crate::model::Loop;
use crate::row::Row;
use crate::rows::*;
use crate::view::{Section, UnitView};

fn check<'a, R: Row<'a>>(v: &UnitView<'a>) -> Result<(), UnitError> {
    for i in 0..v.count(R::SECTION) {
        let r = v.reader(R::SECTION, i);
        R::decode(&r).map_err(|bad| r.err(bad))?;
    }
    Ok(())
}

impl UnitView<'_> {
    pub(crate) fn check_rows(&self) -> Result<(), UnitError> {
        if self.count(Section::Judgments) != 0 {
            return Err(UnitError::BadHeader);
        }
        check::<DepRow>(self)?;
        check::<ExportRow>(self)?;
        check::<TypeRow>(self)?;
        check::<TypeListRow>(self)?;
        check::<SignatureRow>(self)?;
        check::<ClassRow>(self)?;
        check::<FieldRow>(self)?;
        check::<MethodRow>(self)?;
        check::<AnonLayoutRow>(self)?;
        check::<DataRow>(self)?;
        check::<StringRow>(self)?;
        check::<FnNameRow>(self)?;
        check::<FunctionRow>(self)?;
        check::<Loop>(self)?;
        check::<RelocRow>(self)?;
        check::<ScanFactRow>(self)?;
        self.check_code_offsets()
    }

    /// Every loop and relocation a function lists lies inside its code.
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
