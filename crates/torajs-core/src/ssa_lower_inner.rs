//! `lower_inner` — the top-level lowering driver.
//!
//! Invoked once per compile from `ssa_lower::lower_with_arity`. Runs the
//! whole SSA lowering pipeline in order:
//!   0. W1 num_width analysis (see [`crate::num_width`]) over the
//!      check-side monomorphization output (`check_monomorph.rs` —
//!      the mono AST + call retargets arrive via `CheckArtifacts`).
//!   0. Intrinsic-declare batches A/B/C/D (see the four
//!      [`crate::ssa_lower_intrinsics_init_a`]-style siblings).
//!   0.5 Type-alias + TypeDecl + class-tag + may-throw (see
//!       [`crate::ssa_lower_pass_0_5`]).
//!   1. Pre-allocate user-fn FuncIds + record return types (see
//!      [`crate::ssa_lower_pass_1`]).
//!      1.5 Top-level data-global promotion (see
//!      [`crate::ssa_lower_toplevel_globals`]).
//!   2. User FnDecl body lowering (see [`crate::ssa_lower_fn::lower_fn`]).
//!   3. Synthesize main from top-level non-FnDecl stmts (see
//!      [`crate::ssa_lower_pass_3`]).
//!      2B. Lifted-closure body lowering — reversed (see
//!      [`crate::ssa_lower_pass_2b`]).
//!      2.5 Populate pre-registered env-drop bodies (see
//!      [`crate::ssa_lower_pass_2_5`]).
//!      T-24 / T-26.C vtable + ClassLayoutMeta emit (see
//!      [`crate::ssa_lower_module_metadata`]).
//!
//! Passes 2 / 3 / 2B / 2.5 live in [`body_passes`], the env-drop,
//! class-drop, promise and signature setup in [`callable_infra`], and
//! the remaining steps in the sub-fns below.

pub(crate) mod body_passes;
pub(crate) mod body_passes_fn_name;
mod callable_infra;
mod declare;
mod finalize;
mod setup;

use crate::ast::{GenericStructDecls, PropKey};
pub(crate) use body_passes_fn_name::{
    es_arity, intern_fn_source, register_fn_name, strip_static_method_name,
};
use callable_infra::setup_callable_infra;
use declare::declare_intrinsic_batches;
use finalize::{AfterBodiesParts, after_bodies};
use setup::{build_intrinsics_and_boxed_entries, stamp_pool};

use std::collections::{HashMap, HashSet};

use crate::ast::Ast;
use crate::check_monomorph::MonoOutput;
use crate::ssa::{self, Module, TargetFacts, Type};
use crate::ssa_lower_pass_2_5::cell_size;
use crate::{ssa_lower_closure_order::CaptureFacts, ssa_lower_fn::async_setup, ssa_lower_pass_0_5};

pub(crate) fn lower_inner(
    expr_types: &HashMap<crate::ast::ExprId, crate::check::Type>,
    arity_pad_count: &HashMap<crate::ast::ExprId, usize>,
    contextual_any: &std::collections::HashSet<crate::ast::ExprId>,
    mono: &MonoOutput,
    global_spellings: &HashMap<String, String>,
    target: TargetFacts,
) -> Module {
    // A value class the finished SSA contradicts leaves the set, and
    // the whole module lowers again with its arrays holding cells: the
    // set only shrinks, so this ends. Classes are kept out by name:
    // nothing promises a second lowering numbers its structs alike.
    let mut held_as_cells: HashSet<String> = HashSet::new();
    let _settle = ssa::throw_ledger::SettleScope::enter();
    loop {
        let (module, disagree) = lower_once(
            expr_types,
            arity_pad_count,
            contextual_any,
            mono,
            global_spellings,
            &held_as_cells,
            target,
        );
        if disagree.is_empty() {
            return module;
        }
        let before = held_as_cells.len();
        held_as_cells.extend(disagree);
        assert!(
            held_as_cells.len() > before,
            "internal error: a value class contradicted again after it was held as cells"
        );
    }
}

/// One lowering of the module, with the value classes named in
/// `held` kept out; answers the names of the value classes the SSA
/// check contradicted.
fn lower_once(
    expr_types: &HashMap<crate::ast::ExprId, crate::check::Type>,
    arity_pad_count: &HashMap<crate::ast::ExprId, usize>,
    contextual_any: &std::collections::HashSet<crate::ast::ExprId>,
    mono: &MonoOutput,
    global_spellings: &HashMap<String, String>,
    held: &HashSet<String>,
    target: TargetFacts,
) -> (Module, Vec<String>) {
    // the checker already specialized this AST and built its width table
    let ast: &Ast = &mono.mono_ast;
    let (call_retargets, generic_fn_names) = (&mono.call_retargets, &mono.generic_fn_names);
    let num_f64_slots = &mono.widths;

    let mut module = Module {
        target,
        ..Module::default()
    };
    let mut fn_table: crate::ssa::FnTable = Default::default();
    let (init_a, init_b, init_c, init_d) =
        declare_intrinsic_batches(&mut module, &mut fn_table, ast);

    // Pass 0.5: type aliases, the two-phase TypeDecl resolution, the class tag table and the
    // may-throw fixed point. The interner state Pass 1 / 2 thread through (aliases, arr_layouts,
    // fn_sigs, struct_layouts, class tags, the may_throw set, ...) comes back in `Pass05`.
    let mut scans = crate::ssa_lower_ctx_state::ModuleScans::of(ast, expr_types);
    scans.proto_shadow.carry_checked_exec(mono.exec_written);
    let pass05 = ssa_lower_pass_0_5::run(expr_types, &mut module, mono, (held, &scans));
    let aliases = pass05.aliases;
    let mut arr_layouts = pass05.arr_layouts;
    let mut baked_regex_buf = pass05.baked_regex_buf;
    let mut fn_sigs = pass05.fn_sigs;
    let may_throw = pass05.may_throw;
    let facts = pass05.facts;
    let generic_struct_decls = pass05.generic_struct_decls;
    let mut struct_layouts = pass05.struct_layouts;
    let mut inst_memo = pass05.inst_memo;
    let class_name_to_tag = pass05.class_name_to_tag;

    // Pass 1: pre-allocate FuncIds + record correct return types for
    // every user FnDecl, with Pass 0.4 folded in; see
    // [`crate::ssa_lower_pass_1::run`] for the W1 / W4 widening.
    let pass1 = crate::ssa_lower_pass_1::run(
        (ast, may_throw.interim_declared()),
        &mut module,
        &mut fn_table,
        &aliases,
        &mut arr_layouts,
        &mut fn_sigs,
        &generic_struct_decls,
        &mut struct_layouts,
        &mut inst_memo,
        num_f64_slots,
        generic_fn_names,
    );
    let mut fn_sig_ids = pass1.fn_sig_ids;
    let (decl_indices, closure_decls) =
        crate::ssa_lower_closure_order::partition_closure_decls(ast, pass1.decl_indices);

    let infra = setup_callable_infra(
        ast,
        &mut module,
        &mut fn_table,
        &mut fn_sigs,
        &mut fn_sig_ids,
        (&init_a, init_c.weak.weakref_target_dying),
        num_f64_slots,
        &aliases,
        &struct_layouts,
    );

    // M2 — capture-types side channel. The construction site of
    // `Expr::Closure` populates this map (lifted-fn-name → ordered
    // capture types) using the outer scope's local types; the lifted
    // FnDecl's body lowering reads the map to emit env-load preamble
    // instructions for each capture. Construction site always runs
    // before its lifted body in ast.stmts ordering: user FnDecls come
    // first, lifted `__closure_N` decls are appended to the end.
    let mut closure_captures: HashMap<String, Vec<(String, Type, bool, bool)>> = HashMap::new();
    // What each construction site knew of its captures (see `LowerCtx`).
    let mut closure_capture_facts: HashMap<String, CaptureFacts> = HashMap::new();

    let globals = register_toplevel_globals(
        ast,
        &fn_table,
        expr_types,
        global_spellings,
        &aliases,
        &mut arr_layouts,
        &mut fn_sigs,
        &generic_struct_decls,
        &mut struct_layouts,
        &mut inst_memo,
        num_f64_slots,
        &mut module,
    );

    let (anon_stamp_pool, struct_layouts_pass15_len) = stamp_pool(
        (&class_name_to_tag, ast, &aliases),
        (&struct_layouts, &arr_layouts, &fn_sigs),
    );

    // S2.36 — intrinsics + boxed-adapter synthesis moved AFTER the
    // stamp-pool build: the adapters' struct-param coercion call
    // needs each Obj param sid's class_tag, resolved through the
    // same named/anon split the ObjectLit alloc stamping uses.
    // Nothing between the old position and here consumed either
    // output (globals registration is data-slot work).
    let (intrinsics, boxed_entries) = build_intrinsics_and_boxed_entries(
        ast,
        call_retargets,
        &mut module,
        &mut fn_table,
        &mut fn_sigs,
        &mut fn_sig_ids,
        &anon_stamp_pool,
        &class_name_to_tag,
        &aliases,
        &arr_layouts,
        &struct_layouts,
        infra.env_drop_trivial_fid,
        &init_a,
        &init_b,
        &init_c,
        &init_d,
        (&closure_decls, &mut scans, expr_types, num_f64_slots),
    );

    let class_drop_fids: HashMap<u32, ssa::RtBody> =
        infra.class_drops.iter().map(|d| (d.sid.0, d.fid)).collect();
    let suspend = async_setup::preregister(ast, &mut module, &mut fn_table, &mut fn_sigs);
    let drop_hooks = body_passes::run(
        &suspend,
        decl_indices,
        closure_decls,
        &infra.env_drop_fids,
        &infra.env_trace_fids,
        &infra.class_drops,
        ast,
        &mut module,
        &fn_table,
        &infra.signatures,
        &fn_sig_ids,
        &pass1.fn_dflt_lits,
        &intrinsics,
        &aliases,
        &mut arr_layouts,
        &mut baked_regex_buf,
        &mut fn_sigs,
        &mut struct_layouts,
        &mut inst_memo,
        &generic_struct_decls,
        &mut closure_captures,
        &mut closure_capture_facts,
        call_retargets,
        &may_throw,
        &facts,
        &class_name_to_tag,
        &anon_stamp_pool,
        &globals,
        expr_types,
        arity_pad_count,
        contextual_any,
        num_f64_slots,
        &infra.promise_thunks,
        &class_drop_fids,
        &boxed_entries,
        &scans,
    );
    let parts = AfterBodiesParts {
        arr_layouts,
        fn_sigs,
        struct_layouts,
        baked_regex_buf,
        ast,
        class_name_to_tag: &class_name_to_tag,
        aliases: &aliases,
        facts: &facts,
        infra: &infra,
        scans: &scans,
        stamp_pool: &anon_stamp_pool,
        pass15_len: struct_layouts_pass15_len,
        boxed_entries: &boxed_entries,
    };
    after_bodies(&mut module, &mut fn_table, &mut fn_sig_ids, parts);
    let inputs = crate::ssa_lower::throw_settle::Inputs {
        predicted: &may_throw,
        fn_table: &fn_table,
        retargets: call_retargets,
    };
    let settled = crate::ssa_lower::throw_settle::settle(&mut module, inputs);
    scans
        .tag_gates
        .set(scans.tag_gates.get() - settled.stand_ins);
    let (built, ft) = ((&drop_hooks, &intrinsics, &class_drop_fids), &fn_table);
    let tables = (ft, scans.tag_gates.get());
    module.shell_requests = scans.shell_notes.requests();
    let disagree = cell_size::settle(&mut module, &closure_captures, ast, &facts, built, tables);
    (module, setup::struct_names(&aliases, &disagree))
}

/// Pass 1.5 (K.3) — collect + register top-level data globals.
/// Split 2026-07-03 (fn-debt decomp); body verbatim.
#[allow(clippy::too_many_arguments)]
fn register_toplevel_globals(
    ast: &Ast,
    fn_table: &crate::ssa::FnTable,
    expr_types: &HashMap<crate::ast::ExprId, crate::check::Type>,
    global_spellings: &HashMap<String, String>,
    aliases: &HashMap<String, Type>,
    arr_layouts: &mut crate::ssa::ArrLayouts,
    fn_sigs: &mut crate::ssa::FnSigs,
    generic_struct_decls: &GenericStructDecls,
    struct_layouts: &mut Vec<Vec<(PropKey, Type)>>,
    inst_memo: &mut crate::ssa_lower_parse_type::InstMemo,
    num_f64_slots: &crate::num_width::WidthTable,
    module: &mut Module,
) -> crate::ssa_lower::GlobalSlots {
    // Pass 1.5 (K.3) — register top-level data globals. Promotion
    // policy (annotation parsing, the K.3b ast_refs gate, and the
    // localize gate that keeps main-only primitive bindings out of
    // the global space) lives in ssa_lower_toplevel_globals.
    // the user functions whose return is an env cell: a call to one
    // initializes a fn-typed global the way a lifted arrow does
    let cell_fns: HashSet<&str> = fn_table
        .iter()
        .filter(|(_, f)| matches!(module.funcs[f.0 as usize].ret, Type::Closure(_)))
        .map(|(n, _)| n)
        .collect();
    let globals = crate::ssa_lower_toplevel_globals::collect_toplevel_globals(
        ast,
        &cell_fns,
        expr_types,
        global_spellings,
        aliases,
        arr_layouts,
        fn_sigs,
        generic_struct_decls,
        struct_layouts,
        inst_memo,
        num_f64_slots,
    );
    // the deferred instantiations the program names, laid out before
    // the pass-1.5 snapshot of the layouts
    crate::ssa_lower_parse_type::fill_named(
        expr_types,
        aliases,
        arr_layouts,
        fn_sigs,
        generic_struct_decls,
        struct_layouts,
        inst_memo,
    );
    let mut data_globals_out: Vec<ssa::DataGlobal> = globals
        .iter()
        .map(|(name, ty)| ssa::DataGlobal {
            name: name.clone(),
            ty: *ty,
            kind: ssa::DataGlobalKind::Binding,
        })
        .collect();
    crate::ast_closure_param_tag::fn_repr::today::sigs(ast, module, fn_table, &globals);
    push_fncell_slots(ast, &mut data_globals_out);
    // the order is the data layout's; ids are indices of it
    ssa::sort_data_globals(&mut data_globals_out);
    let slots = crate::ssa_lower::GlobalSlots::of(globals, &data_globals_out, fn_table);
    module.data_globals = data_globals_out;
    slots
}

/// RFC 20260717-namedfn-canonical-cell chunk 1 — one hidden
/// zero-init slot per forwarder fn; `ssa_lower_closure`'s
/// canonical arm lazily mints THE fn-object cell into it so every
/// named-fn value site answers the same singleton (ES identity).
/// Deliberately NOT in `globals`: no user-name resolution and no
/// exit drop — the fn object lives for the program, bun-equal.
/// Chunk 2 extends the same singleton scheme to the naked
/// accessor-face mint (fns the forwarder collector doesn't
/// rewrite — nested `__nested___top_*` lifts): one
/// `__fncell_naked_*` slot per FnDecl, 8 zero-init bytes each,
/// lazily minted only if a face ever evaluates.
fn push_fncell_slots(ast: &Ast, data_globals_out: &mut Vec<ssa::DataGlobal>) {
    for stmt in &ast.stmts {
        if let crate::ast::Stmt::FnDecl { name, .. } = stmt {
            // Rotation 599 — `__fwdrecv_` shells get the same per-name
            // slot the plain forwarders have; without it the widened
            // canonical arm would look up a global nobody emitted.
            let naked = !(name.starts_with("__forward_") || name.starts_with("__fwdrecv_"));
            data_globals_out.push(ssa::DataGlobal {
                name: ssa::GlobalTarget::fn_cell_legacy_name(name, naked),
                ty: Type::Ptr,
                kind: ssa::DataGlobalKind::FnCell {
                    of: name.clone(),
                    naked,
                },
            });
        }
    }
}
