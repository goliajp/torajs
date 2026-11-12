//! The pool's lookups by member and symbol row, for resolution,
//! placement and patching.

use super::PeLinkError;
use super::pool::{Pool, SymRef};
use crate::coff::read::object::CoffMemberError;
use crate::member_record::{SectionRecord, SymbolRecord};

impl<'a> Pool<'a> {
    /// Row `row` of `member` as a relocation names it, `Err` when it
    /// names no symbol row.
    pub(super) fn row(&self, member: u32, row: u32) -> Result<SymRef, PeLinkError> {
        if is_row(&self.members[member as usize].symbols, row) {
            Ok(SymRef { member, row })
        } else {
            Err(self.member_error(member, CoffMemberError::BadSymbolIndex { index: row }))
        }
    }

    pub(super) fn symbol(&self, r: SymRef) -> &SymbolRecord<'a> {
        self.members[r.member as usize].symbols[r.row as usize]
            .as_ref()
            .expect("relocations and indexes name symbol rows")
    }

    pub(super) fn section(&self, member: u32, ordinal: u32) -> Option<&SectionRecord<'a>> {
        let i = ordinal.checked_sub(1)?;
        self.members[member as usize].sections.get(i as usize)
    }

    pub(super) fn member_name(&self, member: u32) -> String {
        self.members[member as usize].obj.name.to_string()
    }

    /// Whether `member` was named on the link rather than found in a
    /// `.lib`.
    pub(super) fn is_object(&self, member: u32) -> bool {
        self.members[member as usize].input < self.objects
    }

    pub(super) fn member_error(&self, member: u32, err: CoffMemberError) -> PeLinkError {
        let m = &self.members[member as usize];
        PeLinkError::Member {
            input: m.input,
            member: m.obj.name.to_string(),
            err,
        }
    }
}

/// Whether `row` is a symbol row of `symbols`, not past the table or
/// an auxiliary record.
pub(super) fn is_row(symbols: &[Option<SymbolRecord<'_>>], row: u32) -> bool {
    symbols.get(row as usize).is_some_and(Option::is_some)
}
