//! How a unit names what lies outside it: as the link of a program
//! for the unit's object format spells the name, so the program's
//! link binds a unit's reference the way it binds its own. The names a
//! unit takes from an overlay of the runtime image are a scan fact of
//! the unit, [`OVERLAY_NAMES`]: a program linking the unit links the
//! overlay that defines them all.

use torajs_codegen::reloc::{CodeRef, CodegenHelper};
use torajs_core::ssa::FuncId;
use torajs_core::ssa::RuntimeStatic;
use torajs_link::format::{Elf64, MachO, ObjectFormat, Pe};
use torajs_unit::{ProgramName, ScanFact};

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

/// The name `target` prints as in a diagnostic: a data global by the
/// name its module gives it, anything else as a program's link spells it.
pub fn printed_name(m: &torajs_core::ssa::Module, target: &CodeRef) -> String {
    match target {
        CodeRef::Global(global) => m.global_name(global).into_owned(),
        _ => target.legacy_name().into_owned(),
    }
}

/// The scan fact naming, one per line as the program's link spells
/// them, the runtime names a unit takes from an overlay of the runtime
/// image; a unit that takes none has no such fact.
pub const OVERLAY_NAMES: &str = "overlay_names";

/// The scan fact naming, one per line, the exported generic classes a
/// program reaches through one instance
/// ([`crate::lint::single_instance`]); a unit with none has no such fact.
pub const SINGLE_INSTANCE: &str = "single_instance";

/// A reference to a program symbol as the current linker spells it.
pub fn program_symbol(prefix: &str, name: ProgramName<&str>) -> String {
    match name {
        ProgramName::Named(name) => name.to_string(),
        ProgramName::Vtable(class) => format!("__vtable_{class}"),
        ProgramName::VdDecl(name) | ProgramName::LinkedUnit(name) => [prefix, name].concat(),
    }
}

/// The scan facts of `unit` over its functions `ids`: its link facts,
/// its class cells' escape, the [`OVERLAY_NAMES`] fact when it takes
/// any name from an overlay, and the [`SINGLE_INSTANCE`] fact when it
/// exports a generic class a program reaches through one instance.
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
    let single = crate::lint::single_instance(&unit.surface);
    if !single.is_empty() {
        out.push(ScanFact {
            name: SINGLE_INSTANCE.to_string(),
            data: single.join("\n").into_bytes(),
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
