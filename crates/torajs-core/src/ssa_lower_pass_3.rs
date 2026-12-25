//! Pass 3 of `lower_inner` — synthesize the `main` fn from top-level
//! non-`FnDecl` statements, an empty one when there are none; a unit
//! compiled on its own gets its init instead. Both the synthesized fn
//! and its newly-interned string literals are appended to `module` in
//! lockstep so the StringId counter stays consistent. A module that
//! awaits at its top level gets its body as a function of its own
//! behind the wrapper `main` (`ssa_lower_fn::async_main`). The pass
//! also records which functions are the `Error` unit's and which units
//! the program links (`Module::unit_code`, `Module::linked_units`).

use crate::ast::{GenericStructDecls, PropKey};
use std::collections::HashMap;

use crate::ast::{Ast, ExprId, Stmt};
use crate::num_width::WidthTable;
use crate::ssa::{self, BakedRegexEntry, FuncId, Module, Type};
use crate::ssa_lower::{Intrinsics, synthesize_main};
use crate::ssa_lower_synthesize_main::main_ctx::MainEnv;

#[allow(clippy::too_many_arguments)]
pub(crate) fn run(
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
    declare_unit_faces(ast, module, fn_sig_ids, boxed_entries, fn_sigs);
    // No early return on an empty body: the link entry calls
    // `_main_user` unconditionally, so a comment-only / declaration-
    // only program still needs its (empty) main. The old
    // `top_level.is_empty()` bail was masked by the injected Error
    // hierarchy — every program used to carry its registration
    // statements — and surfaced as `UnresolvedExterns ["_main_user"]`
    // on 18 test262 cases the moment the injection-reachability gate
    // opened (rotation 497; same family as the zero-class desugar
    // bail of rotation 496).
    let top_level: Vec<&Stmt> = ast
        .stmts
        .iter()
        .filter(|s| !matches!(s, Stmt::FnDecl { .. }))
        .collect();
    let string_id_base = module.strings.len();
    // the module body goes right after the functions there are now,
    // and the wrapper `main` after it
    let body = (ast.async_ssa.main).then_some(FuncId(module.funcs.len() as u32));
    let frame_result_reprs = (module.suspend_fns.iter())
        .map(|s| (s.wrapper, s.ret_repr))
        .collect();
    let env = MainEnv {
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
        closure_captures,
        closure_capture_facts,
        call_retargets,
        may_throw_fns: may_throw,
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
    };
    let (main_fn, wrapper, new_strings, holds) = synthesize_main(
        &top_level,
        env,
        string_id_base,
        body,
        (frame_result_reprs, scans),
    );
    for s in new_strings {
        module.strings.push(s);
    }
    if !holds.is_empty() {
        let fid = crate::ssa::FuncId(module.funcs.len() as u32);
        module.call_holds.push((fid, holds));
    }
    push_top_level(ast, module, main_fn, wrapper);
}

/// Give each declaration a linked unit fills (`unit_marks::stub`) the
/// parameters of the signature the program calls it by (a boxed
/// adapter's, its adapter signature), which the link checks the unit's
/// function against whether or not the program calls it directly.
fn declare_unit_faces(
    ast: &Ast,
    module: &mut Module,
    fn_sig_ids: &crate::ssa::id_hash::HashMap<FuncId, ssa::SigId>,
    boxed_entries: &HashMap<FuncId, (FuncId, ssa::SigId)>,
    fn_sigs: &crate::ssa::FnSigs,
) {
    if !ast.units.error_stub().linked() {
        return;
    }
    let boxed: HashMap<FuncId, ssa::SigId> = boxed_entries.values().copied().collect();
    for (i, f) in module.funcs.iter_mut().enumerate() {
        let fid = FuncId(i as u32);
        if !f.is_declaration() || !f.params.is_empty() || !ast.units.error_stub().declares(&f.name)
        {
            continue;
        }
        let Some(sig) = boxed.get(&fid).or_else(|| fn_sig_ids.get(&fid)) else {
            continue;
        };
        for (k, ty) in fn_sigs[sig.0 as usize].0.iter().enumerate() {
            f.add_param(*ty, &format!("p{k}"));
        }
    }
}

/// Append the function the top level lowered into, then the wrapper
/// `main` when there is one; under a unit the former is its init, the
/// first of its entries.
fn push_top_level(
    ast: &Ast,
    module: &mut Module,
    main_fn: ssa::Function,
    wrapper: Option<ssa::Function>,
) {
    let init = FuncId(module.funcs.len() as u32);
    module.funcs.push(main_fn);
    module.unit_entries =
        crate::ssa_lower_synthesize_main::unit_entries::collect(ast, module, init);
    module.unit_code = (module.funcs.iter().enumerate())
        .filter(|(_, f)| ast.units.error_stub().is_unit_code(&f.name))
        .map(|(i, _)| FuncId(i as u32))
        .collect();
    // no class of a unit past the hierarchy's lands as a stub: such a
    // unit goes to the link next to the hierarchy's, never without it
    let stubs = ast.units.stubs.iter().filter_map(|s| s.bytes.clone());
    module.linked_units = stubs.filter(|_| ast.units.error_stub().linked()).collect();
    if let Some(wrapper) = wrapper {
        module.program_entry = Some(FuncId(module.funcs.len() as u32));
        module.funcs.push(wrapper);
    } else if ast.units.unit.is_none() {
        module.program_entry = Some(init);
    }
}
