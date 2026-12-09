//! How a unit names what lies outside it: as the link of a program
//! for the unit's object format spells the name, so the program's
//! link binds a unit's reference the way it binds its own. The names a
//! unit takes from an overlay of the runtime image are a scan fact of
//! the unit, [`OVERLAY_NAMES`]: a program linking the unit links the
//! overlay that defines them all.

use torajs_codegen::reloc::{AsmRelocKind as RelocKind, CodeRef, CodegenHelper};
use torajs_core::ssa::RuntimeStatic;
use torajs_core::ssa::{FuncId, GlobalTarget};
use torajs_link::format::{Elf64, MachO, ObjectFormat, Pe};
use torajs_unit::{ProgramName, ScanFact};

use crate::refs::{Names, RefClass};
use crate::unit::Unit;

/// The symbol prefix the object format of `target` writes.
pub fn symbol_prefix(target: torajs_target::Target) -> &'static str {
    match target.format() {
        torajs_target::Format::MachO => MachO::SYMBOL_PREFIX,
        torajs_target::Format::Elf64 => Elf64::SYMBOL_PREFIX,
        torajs_target::Format::Pe => Pe::SYMBOL_PREFIX,
        torajs_target::Format::WasmComponent => "",
    }
}

/// The scan fact naming, one per line as the program's link spells
/// them, the runtime names a unit takes from an overlay of the runtime
/// image; a unit that takes none has no such fact.
pub const OVERLAY_NAMES: &str = "overlay_names";

/// A reference to a program symbol as the current linker spells it.
pub fn program_symbol(prefix: &str, name: ProgramName<&str>) -> String {
    match name {
        ProgramName::Named(name) => name.to_string(),
        ProgramName::Vtable(class) => format!("__vtable_{class}"),
        ProgramName::VdDecl(name) | ProgramName::LinkedUnit(name) => [prefix, name].concat(),
    }
}

/// The scan facts of `unit` over its functions `ids`: its link facts,
/// its class cells' escape, and the [`OVERLAY_NAMES`] fact when it
/// takes any name from an overlay.
pub(crate) fn scan_facts(unit: &Unit, ids: &[FuncId]) -> Result<Vec<ScanFact>, String> {
    let m = &unit.module;
    let mut out = vec![
        ScanFact {
            name: crate::link_facts::FACT.to_string(),
            data: crate::link_facts::encode(m, ids)?,
        },
        ScanFact {
            name: crate::class_cells::CELLS_ESCAPE.to_string(),
            data: crate::class_cells::encode(m, ids),
        },
    ];
    let names = &unit.refs.overlay_names;
    if !names.is_empty() {
        let link = symbol_prefix(unit.target);
        let spelled: Vec<String> = names.iter().map(|name| [link, name].concat()).collect();
        out.push(ScanFact {
            name: OVERLAY_NAMES.to_string(),
            data: spelled.join("\n").into_bytes(),
        });
    }
    Ok(out)
}

pub(crate) fn is_legacy_runtime_literal(name: &str) -> bool {
    RuntimeStatic::ALL
        .iter()
        .any(|target| target.macho_name() == name)
        || CodegenHelper::ALL
            .iter()
            .any(|helper| helper.macho_name() == name)
}

/// Each function-value cell (`__fncell_*`) the unit's code addresses
/// and its module does not define, once, in the order first met: the
/// unit defines one data global for each, under its prefix. A function
/// value has one identity, its cell, so each must be the cell of a
/// private function of the unit, which no program can take the value
/// of; `Err` names one that is not.
pub(crate) fn fn_cells(unit: &Unit, names: &Names) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for r in unit.funcs.iter().flat_map(|(_, cf)| &cf.relocs) {
        let sym = match &r.kind {
            RelocKind::CallSite { .. } => continue,
            RelocKind::Page21 { target_sym }
            | RelocKind::PageOff12 { target_sym }
            | RelocKind::Pc32 { target_sym }
            | RelocKind::AbsPtr64 { target_sym } => target_sym,
        };
        let CodeRef::Global(GlobalTarget::FnCell { of, .. }) = sym else {
            continue;
        };
        let sym = sym.legacy_name();
        if names.class_of(&r.kind) == Ok(RefClass::FnCell) && !out.iter().any(|name| *name == sym) {
            if !private_cell(unit, of) {
                return Err(format!(
                    "`{sym}`: the cell of no private function of the unit"
                ));
            }
            out.push(sym.into_owned());
        }
    }
    Ok(out)
}

/// Whether the cell `sym` is that of a function of `unit` that keeps no
/// name a program declares: not an entry nor an entry's boxed adapter.
fn private_cell(unit: &Unit, name: &str) -> bool {
    let m = &unit.module;
    let named = |name: &str| unit.funcs.iter().any(|(id, _)| m.func_name(*id) == name);
    let entry = |name: &str| {
        let body = name.strip_prefix("__boxed_").unwrap_or(name);
        m.unit_entries.iter().any(|f| m.func_name(*f) == body)
    };
    named(name) && !entry(name)
}
