//! A program relocation with its target named the way the unit side
//! names it.

use torajs_codegen::reloc::{
    AsmCallTarget as CallTarget, AsmReloc as Reloc, AsmRelocKind as RelocKind, CodeRef,
};
use torajs_core::ssa::{FuncId, Module};
use torajs_target::Target;

use super::{Norm, names};

/// `r` with its target named; a declaration's boxed entry by its name, unless `boxed`
/// (both sides of `--stub` box the same functions, one defined and one declared).
pub(super) fn program_reloc(m: &Module, r: &Reloc, boxed: bool) -> Norm {
    // a runtime declaration as a link (and a unit) names it; a unit's function as itself
    let link = Target::host().map_or("", torajs_unit_build::emit_names::symbol_prefix);
    let name = |n: usize| {
        let id = FuncId(n as u32);
        let runtime = m.funcs[n].is_declaration() && !m.unit_code.contains(&id);
        [if runtime { link } else { "" }, m.func_name(id)].concat()
    };
    let lit = |n: usize, k: &str| {
        let s = &m.strings[n];
        string_text(k, &s.bytes, s.is_latin1)
    };
    let sym = |target: &CodeRef| {
        use torajs_core::ssa::GlobalTarget;
        match target {
            CodeRef::FnAddr(id) | CodeRef::Global(GlobalTarget::FnAddr(id)) => name(id.0 as usize),
            CodeRef::BoxedEntry(id) | CodeRef::Global(GlobalTarget::BoxedEntry(id)) => {
                let n = id.0 as usize;
                if m.funcs[n].is_declaration() && !boxed {
                    name(n)
                } else {
                    format!("boxed {}", name(n))
                }
            }
            CodeRef::StaticStr(id) => lit(id.0 as usize, "str"),
            CodeRef::Str(id) => lit(id.0 as usize, "dstr"),
            _ => torajs_unit_build::emit_names::printed_name(m, target),
        }
    };
    let (kind, target) = match &r.kind {
        RelocKind::CallSite { target } => match target {
            CallTarget::Func(f) => ("call", name(f.0 as usize)),
            CallTarget::Extern(n) => ("call", n.legacy_name().into_owned()),
        },
        RelocKind::Page21 { target_sym } => ("page21", sym(target_sym)),
        RelocKind::PageOff12 { target_sym } => ("pageoff12", sym(target_sym)),
        RelocKind::Pc32 { target_sym } => ("pc32", sym(target_sym)),
        RelocKind::AbsPtr64 { target_sym } => ("abs64", sym(target_sym)),
    };
    (r.byte_offset, kind, names::unmangle(&target))
}

pub(super) fn string_text(kind: &str, bytes: &[u8], latin1: bool) -> String {
    let enc = if latin1 { "l" } else { "u" };
    format!("{kind} {enc}\"{}\"", bytes.escape_ascii())
}
