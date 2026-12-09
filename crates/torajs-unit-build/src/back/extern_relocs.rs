//! Rewrites `Func(fid)` call-site relocs whose target is an SSA extern declaration into
//! `Extern("_<name>")` so the link layer resolves them through the
//! archive symbol table (`___torajs_*` Apple form) instead of a
//! stale fn_vaddrs slot. Page21 / PageOff12 / Pc32 / AbsPtr64 relocs whose
//! `target_sym = "__torajs_fn_<fid>"` point at an extern get the
//! same treatment — FnAddr of an extern becomes an external sym ref.

use torajs_codegen::reloc::{CallTarget, CodeRef, RelocKind};
use torajs_core::ssa::{FuncId, GlobalTarget};
use torajs_link::format::{MachO, ObjectFormat};

use crate::emit_names::is_legacy_runtime_literal;

use super::units::Slot;

/// Spell generated addresses once placement has identified external functions.
pub(super) fn lower_body_relocs<F: ObjectFormat>(
    compiled: &mut [torajs_codegen::CompiledFunction],
    slots: &mut [Slot<'_>],
) {
    for i in 0..slots.len() {
        let Slot::Body(relocs) = &mut slots[i] else {
            continue;
        };
        let relocs = std::mem::take(relocs);
        compiled[i].relocs = relocs
            .into_iter()
            .map(|r| {
                r.map_symbol(|target| {
                    let id = match &target {
                        CodeRef::FnAddr(id) | CodeRef::Global(GlobalTarget::FnAddr(id)) => {
                            Some(id.0 as usize)
                        }
                        CodeRef::Global(GlobalTarget::Data(name)) => {
                            if F::SYMBOL_PREFIX != MachO::SYMBOL_PREFIX
                                && is_legacy_runtime_literal(name)
                            {
                                return F::c_symbol(&name[MachO::SYMBOL_PREFIX.len()..]);
                            }
                            bl_tmp_alias_text_rewrite(name)
                        }
                        CodeRef::Global(GlobalTarget::Runtime(slot)) => {
                            return F::c_symbol(&slot.macho_name()[MachO::SYMBOL_PREFIX.len()..]);
                        }
                        CodeRef::Helper(helper) => {
                            return F::c_symbol(&helper.macho_name()[MachO::SYMBOL_PREFIX.len()..]);
                        }
                        _ => None,
                    };
                    if let Some(id) = id
                        && let Some(Slot::External { c_name }) = slots.get(id)
                    {
                        return F::c_symbol(c_name);
                    }
                    target.legacy_name().into_owned()
                })
            })
            .collect();
    }
}

/// Respell, for `F`, every reference to a runtime definition the SSA or
/// the code generator names by a constant of its own: those come in
/// Mach-O's spelling in the v6 unit. Nothing to do for Mach-O.
pub(crate) fn respell_runtime_literals<F: ObjectFormat>(
    compiled: &mut [torajs_codegen::CompiledFunction],
) {
    if F::SYMBOL_PREFIX == MachO::SYMBOL_PREFIX {
        return;
    }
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
        if is_legacy_runtime_literal(name) {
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
pub(super) fn rewrite_extern_relocs<F: ObjectFormat>(
    compiled: &mut [torajs_codegen::CompiledFunction],
    slots: &[Slot<'_>],
    vd_binds: &[(FuncId, FuncId)],
) {
    bind_vd_calls(compiled, vd_binds);
    for (cf, slot) in compiled.iter_mut().zip(slots) {
        for r in cf.relocs.iter_mut() {
            match &mut r.kind {
                RelocKind::CallSite {
                    target: CallTarget::Func(fid),
                } => {
                    if let Slot::External { c_name } = &slots[fid.0 as usize] {
                        r.kind = RelocKind::CallSite {
                            target: CallTarget::Extern([F::SYMBOL_PREFIX, c_name].concat()),
                        };
                    }
                }
                RelocKind::Page21 { target_sym }
                | RelocKind::PageOff12 { target_sym }
                | RelocKind::Pc32 { target_sym }
                | RelocKind::AbsPtr64 { target_sym } => {
                    if !matches!(slot, Slot::Body(_))
                        && let Some(fid) = bl_tmp_alias_text_rewrite(target_sym)
                        && let Some(Slot::External { c_name }) = slots.get(fid)
                    {
                        *target_sym = [F::SYMBOL_PREFIX, c_name].concat();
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
fn bind_vd_calls(compiled: &mut [torajs_codegen::CompiledFunction], binds: &[(FuncId, FuncId)]) {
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
#[inline]
fn bl_tmp_alias_text_rewrite(sym: &str) -> Option<usize> {
    sym.strip_prefix("__torajs_fn_")
        .and_then(|tail| tail.parse().ok())
}
