//! The bodies Pass 2B lowers for one lifted closure: the stub of a
//! dead orphan, else the body and, when it has one, its owned copy
//! (`ssa_lower_tail_call::own`).

use std::collections::HashMap;

use crate::ast::{Ast, ExprId, GenericStructDecls, PropKey, Stmt};
use crate::num_width::WidthTable;
use crate::ssa::{self, BakedRegexEntry, FuncId, Module, Type};
use crate::ssa_lower::Intrinsics;
use crate::ssa_lower_fn::async_setup;

/// Definition shell for a dead orphan closure (see the gate in
/// [`super::run`]): mirrors the pass-1 signature so every synthesized
/// reference (boxed-entry adapter, fn-addr tables) links, and
/// terminates with `unreachable` — no construction site exists, so
/// no fn value can ever carry its address and the body cannot run.
fn synth_dead_orphan_stub(
    name: &str,
    fid: FuncId,
    fn_sig_ids: &crate::ssa::id_hash::HashMap<FuncId, ssa::SigId>,
    fn_sigs: &[(Vec<Type>, Type)],
    signatures: &crate::ssa::id_hash::HashMap<FuncId, Type>,
) -> ssa::Function {
    let ret_ty = signatures.get(&fid).copied().unwrap_or(Type::Void);
    let mut f = ssa::Function::new(name, ret_ty);
    if let Some(sid) = fn_sig_ids.get(&fid) {
        for (i, ty) in fn_sigs[sid.0 as usize].0.iter().enumerate() {
            f.add_param(*ty, &format!("p{i}"));
        }
    }
    let entry = f.add_block();
    f.set_term(entry, crate::ssa::Terminator::Unreachable);
    f
}

#[allow(clippy::too_many_arguments)]
pub(super) fn lower(
    dead_orphan: bool,
    fid: FuncId,
    name: &str,
    params: &[crate::ast::Param],
    return_type: Option<&str>,
    body: &[Stmt],
    suspend: &crate::ssa_lower_fn::async_setup::SuspendSetup,
    ast: &Ast,
    module: &mut Module,
    fn_table: &crate::ssa::FnTable,
    signatures: &crate::ssa::id_hash::HashMap<FuncId, Type>,
    fn_sig_ids: &crate::ssa::id_hash::HashMap<FuncId, ssa::SigId>,
    fn_dflt_lits: &crate::ssa_lower_boxed_entry::FnDfltLits,
    intrinsics: &Intrinsics,
    aliases: &HashMap<String, Type>,
    arr_layouts: &mut crate::ssa::ArrLayouts,
    baked_regex_buf: &mut Vec<BakedRegexEntry>,
    fn_sigs: &mut crate::ssa::FnSigs,
    struct_layouts: &mut Vec<Vec<(PropKey, Type)>>,
    inst_memo: &mut crate::ssa_lower_parse_type::InstMemo,
    generic_struct_decls: &GenericStructDecls,
    closure_captures: &mut HashMap<String, Vec<(String, Type, bool, bool)>>,
    closure_capture_facts: &mut HashMap<String, crate::ssa_lower_closure_order::CaptureFacts>,
    call_retargets: &HashMap<ExprId, String>,
    may_throw: &crate::ssa_lower::throw_calls::Predicted,
    facts: &crate::ssa_lower::proofs::ProgramFactsRc,
    class_name_to_tag: &HashMap<String, u32>,
    anon_stamp_pool: &crate::ssa_lower_anon_stamp::AnonStampPoolCell,
    globals: &crate::ssa_lower::GlobalSlots,
    expr_types: &HashMap<ExprId, crate::check::Type>,
    arity_pad_count: &HashMap<ExprId, usize>,
    contextual_any: &std::collections::HashSet<ExprId>,
    num_f64_slots: &WidthTable,
    promise_thunks: &crate::ssa_lower_promise_thunk::PromiseThunks,
    class_drop_fids: &std::collections::HashMap<u32, crate::ssa::RtBody>,
    boxed_entries: &HashMap<FuncId, (FuncId, ssa::SigId)>,
    scans: &crate::ssa_lower_ctx_state::ModuleScans,
) {
    let own = scans.tail_own.of(name);
    if dead_orphan {
        // The definition must still exist — the boxed-entry
        // adapter (synthesized for every lifted closure)
        // calls the body by FuncId, so an empty shell leaves
        // an unresolved extern at link time.
        let stub = synth_dead_orphan_stub(name, fid, fn_sig_ids, fn_sigs, signatures);
        if let Some(own) = own {
            let mut copy = stub.clone();
            copy.name = crate::ssa_lower_tail_call::own::copy_name(name).into();
            module.funcs[own.body.0 as usize] = copy;
        }
        module.funcs[fid.0 as usize] = stub;
        return;
    }
    for copy in [false, true] {
        let Some(target) = (if copy { own.map(|o| o.body) } else { Some(fid) }) else {
            break;
        };
        scans.tail_own.set_lowering_copy(copy);
        let string_id_base = module.strings.len();
        let (mut f, new_strings, holds) = crate::ssa_lower_fn::lower_fn(
            name,
            params,
            return_type,
            body,
            ast,
            fn_table,
            signatures,
            fn_sig_ids,
            fn_dflt_lits,
            intrinsics,
            aliases,
            arr_layouts,
            baked_regex_buf,
            fn_sigs,
            struct_layouts,
            inst_memo,
            generic_struct_decls,
            string_id_base,
            closure_captures,
            closure_capture_facts,
            call_retargets,
            may_throw,
            facts,
            class_name_to_tag,
            anon_stamp_pool,
            globals,
            expr_types,
            arity_pad_count,
            contextual_any,
            num_f64_slots,
            promise_thunks,
            class_drop_fids,
            boxed_entries,
            scans,
        );
        scans.tail_own.set_lowering_copy(false);
        if copy {
            crate::ssa_lower_tail_call::own::name_copy(&mut f, name);
        }
        async_setup::install(module, target, (f, holds), suspend, intrinsics, arr_layouts);
        for s in new_strings {
            module.strings.push(s);
        }
    }
}
