//! The placement counts a linked unit's build prints on request.

use torajs_codegen::reloc::{AsmCallTarget, AsmRelocKind, CodeRef};
use torajs_core::ssa::{FuncId, GlobalTarget, Module};

use super::Slot;

/// Print the placement counts; the caller checks that a unit is linked
/// and `TORAJS_UNIT_STUB_DIAG` is set.
pub(in crate::back) fn report_placement(module: &Module, kinds: &[Slot<'_>]) {
    let from_unit = |id: FuncId| matches!(kinds.get(id.0 as usize), Some(Slot::Unit));
    let (declared, appended) = kinds.split_at(module.funcs.len());
    let count = |slots: &[Slot<'_>]| {
        slots
            .iter()
            .filter(|slot| matches!(slot, Slot::Unit))
            .count()
    };
    let mut calls = 0;
    let mut addrs = 0;
    let mut boxed = 0;
    for reloc in kinds
        .iter()
        .filter_map(|slot| match slot {
            Slot::Body(relocs) => Some(relocs.as_slice()),
            _ => None,
        })
        .flatten()
    {
        let address = match &reloc.kind {
            AsmRelocKind::CallSite {
                target: AsmCallTarget::Func(id),
            } => {
                let callee = module
                    .vd_binds
                    .iter()
                    .find_map(|(decl, body)| (*id == *decl).then_some(*body))
                    .unwrap_or(*id);
                calls += usize::from(from_unit(callee));
                continue;
            }
            AsmRelocKind::CallSite { .. } => continue,
            AsmRelocKind::Page21 { target_sym }
            | AsmRelocKind::PageOff12 { target_sym }
            | AsmRelocKind::Pc32 { target_sym }
            | AsmRelocKind::AbsPtr64 { target_sym } => target_sym,
        };
        match address {
            CodeRef::FnAddr(id) | CodeRef::Global(GlobalTarget::FnAddr(id)) => {
                addrs += usize::from(from_unit(*id));
            }
            CodeRef::BoxedEntry(id) | CodeRef::Global(GlobalTarget::BoxedEntry(id)) => {
                boxed += usize::from(from_unit(*id));
            }
            _ => {}
        }
    }
    eprintln!(
        "unit-slots unit_declared={} unit_appended={} calls_to_unit={calls} addresses_of_unit={addrs} boxed_entries_of_unit={boxed}",
        count(declared),
        count(appended),
    );
}
