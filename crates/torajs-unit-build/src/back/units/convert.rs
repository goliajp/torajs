//! A placed unit function's rows in the program's terms: its
//! relocations, its judgment facts and its frame.

use torajs_codegen::frame::FrameLayout;
use torajs_link::symbol::lt::{CallTarget, Reloc, RelocKind};
use torajs_link::symbol::{ProgramName, program_symbol, unit_program_reference};
use torajs_unit as fmt;
use torajs_unit::{FunctionRow, RelocRow, RelocTargetRef, ScanFactRow, UnitView};

use crate::link_facts;

use super::strings::Strings;
use super::{PlacedFacts, stop};

/// Data row `row` of the unit: a link places one unit, its first. The
/// row's name takes no part, so two rows of one name are two symbols.
pub(super) fn unit_data(row: u32) -> ProgramName<'static> {
    ProgramName::UnitData { unit: 0, row }
}

/// The relocation `r` of the unit's code in the program's terms.
pub(super) fn reloc<F: torajs_link::format::ObjectFormat>(
    view: &UnitView,
    slots: &[Option<usize>],
    strings: &mut Strings,
    r: RelocRow,
) -> Reloc {
    let slot = |j: u32| slots[j as usize].expect("a reached function has a slot");
    let kind = if r.kind == fmt::RelocKind::CallSite {
        let target = match r.target {
            RelocTargetRef::Func(j) => CallTarget::Func(torajs_core::ssa::FuncId(slot(j) as u32)),
            RelocTargetRef::Runtime(name) => CallTarget::Extern(F::c_symbol(name)),
            RelocTargetRef::Program(name) => CallTarget::Extern(unit_program_reference::<F>(name)),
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
                program_symbol(ProgramName::StrLit(strings.unit(view, s) as u32)).into_symbol()
            }
            RelocTargetRef::DynStr(s) => {
                program_symbol(ProgramName::StrDyn(strings.unit(view, s) as u32)).into_symbol()
            }
            RelocTargetRef::Data(d) => program_symbol(unit_data(d)).into_symbol(),
            RelocTargetRef::Runtime(name) => F::c_symbol(name),
            RelocTargetRef::Program(name) => unit_program_reference::<F>(name),
        };
        match r.kind {
            fmt::RelocKind::Page21 => RelocKind::Page21 { target_sym: sym },
            fmt::RelocKind::PageOff12 => RelocKind::PageOff12 { target_sym: sym },
            fmt::RelocKind::Pc32 => RelocKind::Pc32 { target_sym: sym },
            fmt::RelocKind::AbsPtr64 => RelocKind::AbsPtr64 { target_sym: sym },
            fmt::RelocKind::CallSite => unreachable!("matched above"),
        }
    };
    Reloc {
        byte_offset: r.offset,
        kind,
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
