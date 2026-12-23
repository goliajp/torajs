//! A placed unit function's rows in the program's terms: its
//! relocations, its judgment facts and its frame.

use torajs_codegen::frame::FrameLayout;
use torajs_core::ssa::FuncId;
use torajs_link::symbol::lt::{CallTarget, Reloc, RelocKind};
use torajs_link::symbol::{ProgramName, program_symbol, unit_program_reference};
use torajs_unit as fmt;
use torajs_unit::{
    FunctionRow, ProgramName as UnitName, RelocRow, RelocTargetRef, ScanFactRow, UnitView,
};

use crate::link_facts;

use super::by_name::{ByName, Lands, PlaceError};
use super::strings::Strings;
use super::{PlacedFacts, stop};

/// One unit of the link being placed: its rows, its place in link
/// order, the slot of each of its functions, and where a reference by
/// name lands.
pub(super) struct At<'v, 'a> {
    pub view: &'v UnitView<'a>,
    pub unit: u32,
    pub slots: &'v [Option<usize>],
    pub by_name: &'v ByName<'a>,
}

/// Data row `row` of the `unit`th unit the link places. The row's name
/// takes no part, so two rows of one name are two symbols.
pub(super) fn unit_data(unit: u32, row: u32) -> ProgramName<'static> {
    ProgramName::UnitData { unit, row }
}

/// The relocation `r` of the unit's code in the program's terms.
pub(super) fn reloc<F: torajs_link::format::ObjectFormat>(
    at: &At,
    strings: &mut Strings,
    r: RelocRow,
) -> Result<Reloc, PlaceError> {
    let slot = |j: u32| at.slots[j as usize].expect("a reached function has a slot");
    let kind = if r.kind == fmt::RelocKind::CallSite {
        let target = match r.target {
            RelocTargetRef::Func(j) => CallTarget::Func(FuncId(slot(j) as u32)),
            RelocTargetRef::Runtime(name) => CallTarget::Extern(F::c_symbol(name)),
            RelocTargetRef::Program(name @ UnitName::Vtable(_)) => {
                CallTarget::Extern(unit_program_reference::<F>(name))
            }
            RelocTargetRef::Program(
                UnitName::VdDecl(n) | UnitName::LinkedUnit(n) | UnitName::Named(n),
            ) => CallTarget::Func(FuncId(by_slot(at.by_name, n)?.0)),
            other => stop(&format!("a call to {other:?}")),
        };
        RelocKind::CallSite { target }
    } else {
        let sym = match r.target {
            RelocTargetRef::Func(j) => {
                program_symbol(ProgramName::FnAddr(slot(j) as u32)).into_symbol()
            }
            RelocTargetRef::BoxedEntry(j) => {
                program_symbol(ProgramName::BoxedEntry(slot(j) as u32)).into_symbol()
            }
            RelocTargetRef::StaticStr(s) => {
                program_symbol(ProgramName::StrLit(strings.unit(at.view, s) as u32)).into_symbol()
            }
            RelocTargetRef::DynStr(s) => {
                program_symbol(ProgramName::StrDyn(strings.unit(at.view, s) as u32)).into_symbol()
            }
            RelocTargetRef::Data(d) => program_symbol(unit_data(at.unit, d)).into_symbol(),
            RelocTargetRef::Runtime(name) => F::c_symbol(name),
            RelocTargetRef::Program(name @ UnitName::Vtable(_)) => {
                unit_program_reference::<F>(name)
            }
            RelocTargetRef::Program(
                UnitName::VdDecl(n) | UnitName::LinkedUnit(n) | UnitName::Named(n),
            ) => match by_slot(at.by_name, n)? {
                (_, Some(c_name)) => F::c_symbol(c_name),
                (slot, None) => program_symbol(ProgramName::FnAddr(slot)).into_symbol(),
            },
        };
        match r.kind {
            fmt::RelocKind::Page21 => RelocKind::Page21 { target_sym: sym },
            fmt::RelocKind::PageOff12 => RelocKind::PageOff12 { target_sym: sym },
            fmt::RelocKind::Pc32 => RelocKind::Pc32 { target_sym: sym },
            fmt::RelocKind::AbsPtr64 => RelocKind::AbsPtr64 { target_sym: sym },
            fmt::RelocKind::CallSite => unreachable!("matched above"),
        }
    };
    Ok(Reloc {
        byte_offset: r.offset,
        kind,
    })
}

/// The slot a reference by the name `n` (`VdDecl`, `LinkedUnit`,
/// `Named`) lands on, with the C name of an external function. A name
/// not in the table is a unit that does not fit the program; an unbound
/// `__vd_` declaration has no body to land on.
fn by_slot<'a>(by_name: &ByName<'a>, n: &str) -> Result<(u32, Option<&'a str>), PlaceError> {
    match by_name.get(n) {
        Some(&Lands::Slot(slot)) => Ok((slot as u32, None)),
        Some(&Lands::External { slot, c_name }) => Ok((slot as u32, Some(c_name))),
        Some(Lands::Unbound) => Err(PlaceError::unbound(n)),
        None => stop(&format!(
            "it references `{n}`, which is neither a function of a linked unit \
             nor a `__vd_` declaration bound to a function of the program \
             or a linked unit, or to an external one"
        )),
    }
}

/// The judgment facts of each placed function the unit records.
pub(super) fn facts(view: &UnitView, slots: &[Option<usize>]) -> Vec<PlacedFacts> {
    let Some(fact) = view
        .rows::<ScanFactRow>()
        .find(|f| f.name == link_facts::FACT)
    else {
        stop("it records no judgment facts");
    };
    let read = link_facts::decode(fact.data).unwrap_or_else(|e| stop(&e));
    read.into_iter()
        .filter_map(|(u, facts)| {
            let slot = (*slots.get(u as usize)?)?;
            let symbol = view.row::<FunctionRow>(u as usize).symbol.to_string();
            Some(PlacedFacts {
                slot,
                symbol,
                facts,
            })
        })
        .collect()
}

pub(super) fn frame(f: &fmt::Frame) -> FrameLayout {
    FrameLayout {
        alloca_bytes: f.alloca_bytes,
        callee_saved_gpr_mask: f.callee_saved_gpr_mask,
        callee_saved_fpr_mask: f.callee_saved_fpr_mask,
        fpr_save_bytes: f.fpr_save_bytes,
        uses_calls: f.uses_calls,
        zeroed: (f.zeroed).map(|g| torajs_codegen::reg::Gpr::from_number(g as u8)),
        in_slots: f.in_slots,
        pops: f.pops,
    }
}
