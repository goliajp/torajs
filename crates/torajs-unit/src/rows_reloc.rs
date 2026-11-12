//! The relocation rows: a function's, patching its code, and a data
//! global's, writing an address into its initial bytes. Both name
//! their target the same way.

use crate::codes::*;
use crate::model::RelocKind;
use crate::row::{Bad, Reader, Row, Sealed};
use crate::rows::row;
use crate::view::Section;

/// [`RelocTarget`](crate::RelocTarget) with the name borrowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelocTargetRef<'a> {
    Func(u32),
    BoxedEntry(u32),
    StaticStr(u32),
    DynStr(u32),
    Data(u32),
    Name(&'a str),
}

impl<'a> Reader<'_, 'a> {
    /// A relocation target `{ target_kind, a, b }` at words `i..i + 3`.
    fn reloc_target(&self, i: usize) -> Result<RelocTargetRef<'a>, Bad> {
        let indexed = |of| {
            if self.u(i + 2) != 0 {
                return Err(Bad::Code);
            }
            self.index(i + 1, of)
        };
        Ok(match self.u(i) {
            TARGET_FUNC => RelocTargetRef::Func(indexed(Section::Functions)?),
            TARGET_BOXED_ENTRY => RelocTargetRef::BoxedEntry(indexed(Section::Functions)?),
            TARGET_STATIC_STR => RelocTargetRef::StaticStr(indexed(Section::Strings)?),
            TARGET_DYN_STR => RelocTargetRef::DynStr(indexed(Section::Strings)?),
            TARGET_DATA => RelocTargetRef::Data(indexed(Section::Data)?),
            TARGET_NAME => RelocTargetRef::Name(self.name(i + 1)?),
            _ => return Err(Bad::Code),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelocRow<'a> {
    pub offset: u32,
    pub kind: RelocKind,
    pub target: RelocTargetRef<'a>,
}

row!(RelocRow<'a>, Relocs, |r| Ok(RelocRow {
    offset: r.u(0),
    kind: RelocKind::from_code(r.u(1)).ok_or(Bad::Code)?,
    target: r.reloc_target(2)?,
}));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataRelocRow<'a> {
    pub data: u32,
    pub offset: u32,
    /// Always [`RelocKind::AbsPtr64`].
    pub kind: RelocKind,
    pub target: RelocTargetRef<'a>,
}

row!(DataRelocRow<'a>, DataRelocs, |r| {
    let (data, offset) = (r.index(0, Section::Data)?, r.u(1));
    let kind = match RelocKind::from_code(r.u(2)) {
        Some(k @ RelocKind::AbsPtr64) => k,
        _ => return Err(Bad::Code),
    };
    // the init length word of the data row
    let init_len = r.view.reader(Section::Data, data as usize).u(5);
    if offset as u64 + kind.width() as u64 > init_len as u64 {
        return Err(Bad::Code);
    }
    Ok(DataRelocRow {
        data,
        offset,
        kind,
        target: r.reloc_target(3)?,
    })
});
