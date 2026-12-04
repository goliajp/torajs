//! The tail of the monomorphization pass: drain the any-widen
//! fixpoint, hand the checker's side tables over to the AST the
//! lowerer reads, and build the num-width table over that final AST.
//!
//! The width table is built here rather than at the start of lowering
//! so the check pipeline can read its escape facts: a typed array
//! whose alias class escapes into the `any` world lowers as an
//! `Arr<Any>`, and its callbacks need what the checker mints for
//! values called through `any`. Lowering reads the same table, built
//! once from the same inputs.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::ast::{Ast, ExprId, Stmt};
use crate::check::Checker;
use crate::check_monomorph::{MonoOutput, WorkItem};
use crate::check_monomorph_any_widen::struct_escape::escaped_cb;
use crate::num_width::WidthTable;
use crate::ssa_lower_generics_monomorph::Generics;
use requested_shells::mint_requested;

mod requested_shells;

/// A specialization of an async function that suspends over a frame
/// (`ast::desugar_async_ssa_gate`) suspends too: its body is a clone
/// of the original's, with the same awaits, no `try` turning a throw
/// into the rejection, and bare returns only such a lowering settles
/// the result with. A specialization of a specialization follows.
fn carry_async_ssa(ast: &mut Ast, cache: &HashMap<(String, Vec<String>), String>) {
    loop {
        let fns = &ast.async_ssa.fns;
        let more: Vec<String> = (cache.iter())
            .filter(|((orig, _), mono)| fns.contains(orig) && !fns.contains(*mono))
            .map(|(_, mono)| mono.clone())
            .collect();
        if more.is_empty() {
            return;
        }
        ast.async_ssa.fns.extend(more);
    }
}

/// Run the any-widen fixpoint to completion and assemble the
/// [`MonoOutput`] the lowerer consumes. The width table is built over
/// the final AST; when it shows callbacks of escaped arrays without a
/// twin (`struct_escape::escaped_cb`), those are minted, the fixpoint
/// drains again, and the table is rebuilt over the grown AST.
#[allow(clippy::too_many_arguments)]
pub(crate) fn finish(
    c: &mut Checker,
    mut owned_ast: Ast,
    generics: &Generics,
    cache: &mut HashMap<(String, Vec<String>), String>,
    worklist: &mut VecDeque<WorkItem>,
    mut call_retargets: HashMap<ExprId, String>,
    mut mono_decls: Vec<Stmt>,
    mut generic_fn_names: HashSet<String>,
) -> MonoOutput {
    let (mut tried_shells, mut tried_requests) = (HashSet::new(), HashSet::new());
    loop {
        // retarget every admitted `Array(Any)`-into-`Array(T)` call site to
        // an any-widened clone; alternates with the generic worklist
        crate::check_monomorph_any_widen::run(
            c,
            &mut owned_ast,
            generics,
            cache,
            worklist,
            &mut call_retargets,
            &mut mono_decls,
            &mut generic_fn_names,
        );
        let appended = mono_decls.len();
        owned_ast.stmts.append(&mut mono_decls);
        carry_async_ssa(&mut owned_ast, cache);
        unpad_defaults(c, &mut owned_ast, generics, cache, &call_retargets);
        let widths = hand_over(c, &mut owned_ast, &call_retargets);
        let minted = escaped_cb::mint_escaped_callback_twins(
            c,
            &mut owned_ast,
            generics,
            cache,
            worklist,
            &mut call_retargets,
            &mut mono_decls,
            &generic_fn_names,
            &mut tried_shells,
            &widths,
        );
        if !minted && !mint_requested(c, &mut owned_ast, &mut tried_requests) {
            crate::check_monomorph_any_widen::struct_escape::refuse_untwinned(
                c,
                &owned_ast,
                &generic_fn_names,
            );
            super::unreached_closures::skip_unreached(&owned_ast, &mut generic_fn_names);
            let specs = std::mem::take(&mut c.spec_graph).settle(&call_retargets);
            if crate::num_width::alias_view::on() {
                super::alias_report::print(&owned_ast, &specs);
            }
            return MonoOutput {
                mono_ast: owned_ast,
                call_retargets,
                generic_fn_names,
                widths,
                specs,
                exec_written: c.proto_shadow.exec_written(),
            };
        }
        mono_decls = hold_apart(&mut owned_ast, appended, mono_decls);
    }
}

/// Both default-unpadding passes over the any-widened clones, moved
/// defaults first.
fn unpad_defaults(
    c: &mut Checker,
    owned_ast: &mut Ast,
    generics: &Generics,
    cache: &HashMap<(String, Vec<String>), String>,
    call_retargets: &HashMap<ExprId, String>,
) {
    super::any_fn_param::unpad_moved_defaults(c, owned_ast, generics, cache, call_retargets);
    super::any_fn_param::unpad_widened_defaults(c, owned_ast, call_retargets);
}

/// The fixpoint runs on with the `appended` earlier specializations
/// held apart again, the new twins `minted` behind them.
fn hold_apart(owned_ast: &mut Ast, appended: usize, mut minted: Vec<Stmt>) -> Vec<Stmt> {
    let at = owned_ast.stmts.len() - appended;
    let mut held = owned_ast.stmts.split_off(at);
    held.append(&mut minted);
    held
}

/// Whether some object literal leaves out a field of the struct type
/// the checker recorded for it (`check_assignable::in_declared_order`),
/// or spreads a source that may lack a member it copies.
fn mints_absent_set(ast: &Ast, expr_types: &HashMap<ExprId, crate::check::Type>) -> bool {
    let spreads = |fields: &[(crate::ast::PropKey, ExprId)]| {
        let spread = crate::check_type_of_object_lit::spread_omit_set;
        fields.iter().any(|(n, _)| spread(n).is_some())
    };
    expr_types.iter().any(|(eid, ty)| match ast.get_expr(*eid) {
        crate::ast::Expr::ObjectLit { fields } => {
            let optional =
                matches!(ty, crate::check::Type::Struct(fs) if !fs.optional().is_empty());
            !crate::check_assignable::literal_absent_fields(ty, fields).is_empty()
                || (optional && spreads(fields))
        }
        _ => false,
    })
}

/// The checker's per-group lane verdicts (top-level and from the body
/// checks) ride to the lowerer on the AST it already reads; answers the
/// width table over that AST.
fn hand_over(
    c: &mut Checker,
    owned_ast: &mut Ast,
    call_retargets: &HashMap<ExprId, String>,
) -> WidthTable {
    let url_reads = std::mem::take(&mut c.url_arg_reads);
    crate::ast::injected_globals::url::rewrite_args(owned_ast, url_reads, &mut c.expr_types);
    let fetch_reads = std::mem::take(&mut c.fetch_arg_reads);
    crate::ast::injected_globals::fetch_direct::rewrite_args(
        owned_ast,
        fetch_reads,
        &mut c.expr_types,
    );
    // over every body, specializations and clones included: their
    // checks record faces of their own
    crate::ast_closure_param_tag::fn_repr::why::step(owned_ast, "desugar-check");
    super::let_faces::apply(c, owned_ast);
    crate::ast_closure_param_tag::fn_repr::why::step(owned_ast, "face");
    crate::check_type_of_post_incr::hand_over_params(c, owned_ast);
    owned_ast
        .iter_destr_srcs
        .extend(std::mem::take(&mut c.iter_destr_srcs));
    owned_ast
        .undeclared_reads
        .extend(std::mem::take(&mut c.undeclared_reads));
    owned_ast
        .self_name_writes
        .extend(std::mem::take(&mut c.self_name_writes));
    owned_ast
        .const_writes
        .extend(std::mem::take(&mut c.const_writes));
    owned_ast
        .spec_throws
        .extend(std::mem::take(&mut c.spec_throws));
    owned_ast.mints_absent_set = mints_absent_set(owned_ast, &c.expr_types);
    let origins = std::mem::take(&mut c.widen_clone_origin);
    owned_ast.widen_clone_origin.extend(origins);
    crate::check_monomorph_closures::prune_unresolved_captures(c, owned_ast);
    super::any_ret::retag(owned_ast, &c.expr_types);
    crate::ast_closure_param_tag::fn_repr::why::step(owned_ast, "anyret");
    if let Err(e) = crate::iface_witness::settle(owned_ast) {
        crate::check::DiagPush::push_err(&mut c.errors, e);
    }
    crate::check_assignable::class_crossing::settle(owned_ast);
    // the width analysis below already asks which fields an accessor
    // can reach
    crate::ast::AccessorFieldNames::settle_key_reads(owned_ast, &c.expr_types);
    crate::ast::AccessorFieldNames::settle_shadow_writes(
        owned_ast,
        &c.expr_types,
        c.class_shapes(),
        &c.shadowed_reads.names,
    );
    if !c.shadowed_reads.names.stored.is_empty() {
        let reads = c.shadowed_reads.heap_reads(owned_ast, &c.expr_types);
        owned_ast.accessor_field_names.shadowed.heap_reads = reads;
    }
    owned_ast.mints_absent_set |= owned_ast
        .accessor_field_names
        .shadowed
        .cast_leaves_members_out;
    crate::num_width::analyze_with(
        owned_ast,
        call_retargets,
        &c.demoted_cm_rewrites,
        (&c.expr_types, &c.unions.types),
        &c.twin_fn_stores,
    )
}
