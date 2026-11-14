//! How a unit names what lies outside it: as the link of a program
//! for the unit's object format spells the name, so the program's
//! link binds a unit's reference the way it binds its own.

use torajs_codegen::reloc::RelocKind;
use torajs_link::format::{Elf64, MachO, ObjectFormat, Pe};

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

/// `name` under the prefix `link`: the runtime definitions the SSA and
/// the code generator name by a constant come in Mach-O's spelling,
/// and a program's link respells them for its format the same way.
pub(crate) fn respell(link: &str, name: &str) -> String {
    let literal = torajs_core::ssa::RUNTIME_SYMBOLS.contains(&name)
        || torajs_codegen::RUNTIME_SYMBOLS.contains(&name);
    if literal && link != MachO::SYMBOL_PREFIX {
        return [link, &name[MachO::SYMBOL_PREFIX.len()..]].concat();
    }
    name.to_string()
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
        if names.class_of(&r.kind) == Ok(RefClass::FnCell) && !out.contains(sym) {
            if !private_cell(unit, sym) {
                return Err(format!(
                    "`{sym}`: the cell of no private function of the unit"
                ));
            }
            out.push(sym.clone());
        }
    }
    Ok(out)
}

/// Whether the cell `sym` is that of a function of `unit` that keeps no
/// name a program declares: not an entry nor an entry's boxed adapter.
fn private_cell(unit: &Unit, sym: &str) -> bool {
    let m = &unit.module;
    let named = |name: &str| unit.funcs.iter().any(|(id, _)| m.func_name(*id) == name);
    let entry = |name: &str| {
        let body = name.strip_prefix("__boxed_").unwrap_or(name);
        m.unit_entries.iter().any(|f| m.func_name(*f) == body)
    };
    let of = [
        sym.strip_prefix("__fncell_naked_"),
        sym.strip_prefix("__fncell_"),
    ];
    (of.into_iter().flatten()).any(|f| named(f) && !entry(f))
}
