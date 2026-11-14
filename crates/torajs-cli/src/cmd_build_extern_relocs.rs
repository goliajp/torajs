//! Extract of `rewrite_extern_relocs` + `parse_fn_addr_sym` from
//! [`crate::cmd_build`] (file-size-debt trim). Rewrites `Func(fid)`
//! call-site relocs whose target is an SSA extern declaration into
//! `Extern("_<name>")` so the link layer resolves them through the
//! archive symbol table (`___torajs_*` Apple form) instead of a
//! stale fn_vaddrs slot. Page21 / PageOff12 / Pc32 / AbsPtr64 relocs whose
//! `target_sym = "__torajs_fn_<fid>"` point at an extern get the
//! same treatment — FnAddr of an extern becomes an external sym ref.

use torajs_codegen::reloc::{CallTarget, RelocKind};
use torajs_link::format::{MachO, ObjectFormat};

/// Respell, for `F`, every reference to a runtime definition the SSA or
/// the code generator names by a constant of its own: those come in
/// Mach-O's spelling (`torajs_core::ssa::RUNTIME_SYMBOLS`,
/// `torajs_codegen::RUNTIME_SYMBOLS`). Nothing to do for Mach-O.
pub(crate) fn respell_runtime_literals<F: ObjectFormat>(
    compiled: &mut [torajs_codegen::CompiledFunction],
) {
    if F::SYMBOL_PREFIX == MachO::SYMBOL_PREFIX {
        return;
    }
    let literal = |name: &str| {
        torajs_core::ssa::RUNTIME_SYMBOLS.contains(&name)
            || torajs_codegen::RUNTIME_SYMBOLS.contains(&name)
    };
    for r in compiled.iter_mut().flat_map(|cf| cf.relocs.iter_mut()) {
        let name = match &mut r.kind {
            RelocKind::CallSite {
                target: CallTarget::Extern(name),
            } => name,
            RelocKind::Page21 { target_sym }
            | RelocKind::PageOff12 { target_sym }
            | RelocKind::Pc32 { target_sym }
            | RelocKind::AbsPtr64 { target_sym } => target_sym,
            RelocKind::CallSite {
                target: CallTarget::Func(_),
            } => continue,
        };
        if literal(name) {
            *name = [F::SYMBOL_PREFIX, &name[MachO::SYMBOL_PREFIX.len()..]].concat();
        }
    }
}

/// Rewrite `CallSite{Func(fid)}` relocs that target an extern declaration
/// into `CallSite{Extern("_<name>")}` so the link layer resolves them
/// through the archive symbol table (`___torajs_*` Apple form) instead
/// of a stale fn_vaddrs slot. Page21 / PageOff12 / Pc32 / AbsPtr64 with
/// `target_sym = "__torajs_fn_<fid>"` pointing at an extern get the same
/// treatment — FnAddr of an extern becomes an external sym ref. A call
/// to a bound `__vd_` declaration is first pointed at its body
/// ([`bind_vd_calls`]).
pub(crate) fn rewrite_extern_relocs<F: ObjectFormat>(
    compiled: &mut [torajs_codegen::CompiledFunction],
    module: &torajs_core::ssa::Module,
) {
    bind_vd_calls(compiled, &module.vd_binds);
    let ssa_funcs = &module.funcs;
    // a declaration a placed unit filled is the program's own now
    let is_extern: Vec<bool> = (compiled.iter().enumerate())
        .map(|(i, cf)| ssa_funcs.get(i).is_some_and(|f| f.is_declaration()) && cf.bytes.is_empty())
        .collect();
    for cf in compiled.iter_mut() {
        for r in cf.relocs.iter_mut() {
            match &mut r.kind {
                RelocKind::CallSite {
                    target: CallTarget::Func(fid),
                } if is_extern[fid.0 as usize] => {
                    let name = &ssa_funcs[fid.0 as usize].name;
                    r.kind = RelocKind::CallSite {
                        target: CallTarget::Extern([F::SYMBOL_PREFIX, name].concat()),
                    };
                }
                RelocKind::Page21 { target_sym }
                | RelocKind::PageOff12 { target_sym }
                | RelocKind::Pc32 { target_sym }
                | RelocKind::AbsPtr64 { target_sym } => {
                    if let Some(fid) = parse_fn_addr_sym(target_sym)
                        && fid < is_extern.len()
                        && is_extern[fid]
                    {
                        *target_sym = [F::SYMBOL_PREFIX, &ssa_funcs[fid].name].concat();
                    }
                }
                _ => {}
            }
        }
    }
}

/// Point each call to a `__vd_` declaration at the body it is bound to
/// (`Module::vd_binds`). The code generator emitted the call as one to a
/// declaration, which releases no stack argument, so it carries no
/// addend and enters the body at its first byte: the C entry in front
/// of a body that releases its own.
fn bind_vd_calls(
    compiled: &mut [torajs_codegen::CompiledFunction],
    binds: &[(torajs_core::ssa::FuncId, torajs_core::ssa::FuncId)],
) {
    if binds.is_empty() {
        return;
    }
    let to: std::collections::HashMap<_, _> = binds.iter().copied().collect();
    for r in compiled.iter_mut().flat_map(|cf| cf.relocs.iter_mut()) {
        if let RelocKind::CallSite {
            target: CallTarget::Func(fid),
        } = &mut r.kind
            && let Some(&body) = to.get(fid)
        {
            *fid = body;
        }
    }
}

/// Parse `"__torajs_fn_<n>"` → `<n>` (the original FuncId index), or
/// `None` for any other sym name. Matches the codegen FnAddr convention
/// in `crates/torajs-codegen/src/compile/refs.rs:106`.
fn parse_fn_addr_sym(sym: &str) -> Option<usize> {
    sym.strip_prefix("__torajs_fn_")
        .and_then(|tail| tail.parse().ok())
}
