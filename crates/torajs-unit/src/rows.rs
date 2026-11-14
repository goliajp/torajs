//! The borrowed row types, one per section, and how each is read; the
//! relocation rows are in `rows_reloc`.

use crate::NONE;
use crate::codes::*;
use crate::model::{ExportTarget, Frame, Loop, MethodFlags, MethodKind};
use crate::row::{Bad, Reader, Row, Rows, Sealed};
use crate::rows_reloc::RelocRow;
use crate::view::Section;

macro_rules! row {
    ($ty:ident<$a:lifetime>, $section:ident, |$r:ident| $body:expr) => {
        impl<$a> Sealed for $ty<$a> {}
        impl<$a> Row<$a> for $ty<$a> {
            const SECTION: Section = Section::$section;
            fn decode($r: &Reader<'_, $a>) -> Result<Self, Bad> {
                $body
            }
        }
    };
    ($ty:ident, $section:ident, |$r:ident| $body:expr) => {
        impl Sealed for $ty {}
        impl<'a> Row<'a> for $ty {
            const SECTION: Section = Section::$section;
            fn decode($r: &Reader<'_, 'a>) -> Result<Self, Bad> {
                $body
            }
        }
    };
}
pub(crate) use row;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DepRow<'a> {
    pub name: &'a str,
}
row!(DepRow<'a>, Deps, |r| Ok(DepRow { name: r.name(0)? }));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportRow<'a> {
    pub name: &'a str,
    pub target: ExportTarget,
}
row!(ExportRow<'a>, Exports, |r| {
    let target = match r.u(2) {
        EXPORT_FUNCTION => ExportTarget::Function(r.index(3, Section::Functions)?),
        EXPORT_CLASS => ExportTarget::Class(r.index(3, Section::Classes)?),
        EXPORT_DATA => ExportTarget::Data(r.index(3, Section::Data)?),
        EXPORT_TYPE => ExportTarget::Type(r.index(3, Section::Types)?),
        _ => return Err(Bad::Code),
    };
    Ok(ExportRow {
        name: r.name(0)?,
        target,
    })
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeRow<'a> {
    pub annotation: &'a str,
}
row!(TypeRow<'a>, Types, |r| Ok(TypeRow {
    annotation: r.name(0)?
}));

/// One entry of a signature's parameter list: an index into the types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeListRow {
    pub ty: u32,
}
row!(TypeListRow, TypeLists, |r| Ok(TypeListRow {
    ty: r.index(0, Section::Types)?
}));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignatureRow {
    pub func: u32,
    pub params: Rows<TypeListRow>,
    pub ret: u32,
    pub result_repr: u32,
    pub ssa_params: Rows<TypeListRow>,
    pub ssa_ret: u32,
}
row!(SignatureRow, Signatures, |r| Ok(SignatureRow {
    func: r.index(0, Section::Functions)?,
    params: r.list(1)?,
    ret: r.index(3, Section::Types)?,
    result_repr: r.u(4),
    ssa_params: r.list(5)?,
    ssa_ret: r.index(7, Section::Types)?,
}));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassRow<'a> {
    pub name: &'a str,
    pub parent: Option<u32>,
    pub tag: u32,
    pub ctor: Option<u32>,
    pub drop: Option<u32>,
    pub fields: Rows<FieldRow<'a>>,
    pub is_named: bool,
    pub is_generic: bool,
    pub shown: Option<(u32, u32)>,
}
row!(ClassRow<'a>, Classes, |r| {
    let name = r.name(0)?;
    Ok(ClassRow {
        name,
        parent: r.opt_index(2, Section::Classes)?,
        tag: r.tag(3)?,
        ctor: r.opt_index(4, Section::Functions)?,
        drop: r.opt_index(5, Section::Functions)?,
        fields: r.list(6)?,
        is_named: r.flag(8)?,
        is_generic: r.flag(9)?,
        shown: shown(name, r.u(10), r.u(11))?,
    })
});

/// A class's shown part `{ off, len }`: absent, or a byte range of its
/// name that splits no character.
fn shown(name: &str, off: u32, len: u32) -> Result<Option<(u32, u32)>, Bad> {
    if off == NONE {
        return if len == 0 { Ok(None) } else { Err(Bad::Code) };
    }
    let end = (off as usize).checked_add(len as usize).ok_or(Bad::Code)?;
    name.get(off as usize..end).ok_or(Bad::Code)?;
    Ok(Some((off, len)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldRow<'a> {
    pub name: &'a str,
    pub offset: u32,
    pub ty: Option<u32>,
    pub type_tag: u8,
}
row!(FieldRow<'a>, Fields, |r| Ok(FieldRow {
    name: r.name(0)?,
    offset: r.u(2),
    ty: r.opt_index(3, Section::Types)?,
    type_tag: u8::try_from(r.u(4)).map_err(|_| Bad::Code)?,
}));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MethodRow<'a> {
    pub class: u32,
    pub name: &'a str,
    pub func: u32,
    pub kind: MethodKind,
    pub is_static: bool,
    pub adapter: u32,
    pub twin: Option<u32>,
    pub flags: MethodFlags,
}
row!(MethodRow<'a>, Methods, |r| Ok(MethodRow {
    class: r.index(0, Section::Classes)?,
    name: r.name(1)?,
    func: r.index(3, Section::Functions)?,
    kind: MethodKind::from_code(r.u(4)).ok_or(Bad::Code)?,
    is_static: r.flag(5)?,
    adapter: r.index(6, Section::Functions)?,
    twin: r.opt_index(7, Section::Functions)?,
    flags: MethodFlags::from_code(r.u(8)).ok_or(Bad::Code)?,
}));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnonLayoutRow<'a> {
    pub shape: &'a str,
    pub tag: u32,
}
row!(AnonLayoutRow<'a>, AnonLayouts, |r| Ok(AnonLayoutRow {
    shape: r.name(0)?,
    tag: r.tag(2)?,
}));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataRow<'a> {
    pub name: &'a str,
    pub size: u32,
    pub align: u32,
    pub init: &'a [u8],
    pub ty: Option<u32>,
}
row!(DataRow<'a>, Data, |r| {
    let (name, size, align, init) = (r.name(0)?, r.u(2), r.u(3), r.bytes(4)?);
    if init.len() > size as usize || !align.is_power_of_two() {
        return Err(Bad::Code);
    }
    Ok(DataRow {
        name,
        size,
        align,
        init,
        ty: r.opt_index(6, Section::Types)?,
    })
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StringRow<'a> {
    pub bytes: &'a [u8],
    pub is_latin1: bool,
    pub length: u32,
}
row!(StringRow<'a>, Strings, |r| {
    let (bytes, is_latin1, length) = (r.bytes(0)?, r.flag(2)?, r.u(3));
    let unit = if is_latin1 { 1 } else { 2 };
    if bytes.len() as u64 != length as u64 * unit {
        return Err(Bad::Code);
    }
    Ok(StringRow {
        bytes,
        is_latin1,
        length,
    })
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FnNameRow<'a> {
    pub func: u32,
    pub name: &'a str,
    pub arity: u32,
    pub source: Option<u32>,
}
row!(FnNameRow<'a>, FnNames, |r| Ok(FnNameRow {
    func: r.index(0, Section::Functions)?,
    name: r.name(1)?,
    arity: r.u(3),
    source: r.opt_index(4, Section::Strings)?,
}));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FunctionRow<'a> {
    pub symbol: &'a str,
    pub code: &'a [u8],
    pub frame: Frame,
    pub loops: Rows<Loop>,
    pub relocs: Rows<RelocRow<'a>>,
}
row!(FunctionRow<'a>, Functions, |r| {
    let frame = Frame {
        alloca_bytes: r.u(4),
        callee_saved_gpr_mask: r.u(5),
        callee_saved_fpr_mask: r.u(6),
        fpr_save_bytes: r.u(7),
        uses_calls: r.flag(8)?,
        zeroed: Some(r.u(9)).filter(|&g| g != NONE),
        in_slots: r.u(10),
        pops: r.u(11),
    };
    Ok(FunctionRow {
        symbol: r.name(0)?,
        code: r.bytes(2)?,
        frame,
        loops: r.list(12)?,
        relocs: r.list(14)?,
    })
});

row!(Loop, Loops, |r| {
    let (start, end) = (r.u(0), r.u(1));
    if start > end {
        return Err(Bad::Code);
    }
    Ok(Loop { start, end })
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanFactRow<'a> {
    pub name: &'a str,
    pub data: &'a [u8],
}
row!(ScanFactRow<'a>, ScanFacts, |r| Ok(ScanFactRow {
    name: r.name(0)?,
    data: r.bytes(2)?,
}));
