//! Per-specialization lifted-closure cloning.
//!
//! A generic fn's body may construct lifted closures (arrows,
//! fn-exprs, object-literal methods). Before this pass every
//! specialization shared the ONE lifted FnDecl, so the
//! `closure_captures[fn_name]` side channel — populated per
//! construction site with the OUTER scope's local types — was
//! overwritten by whichever specialization lowered last, and the
//! shared `__env_drop_<name>` / `__env_trace_<name>` bodies walked
//! every other specialization's env with the wrong capture layout
//! (a boolean capture slot dropped as a heap pointer dereferences
//! `VALUE_TRUE = 0x7` — the test262 Iterator.concat exit-139 crash).
//!
//! The orthodox shape is the C++ / Rust generic-lambda model: a
//! closure defined inside a template body is instantiated PER
//! specialization. Each spec therefore clones every lifted closure
//! its body references (nested ones recursively), renamed with the
//! spec's `$$_...` suffix; the original decls join the lower-side
//! skip set (their only construction sites lived in the generic
//! body, which never lowers).
//!
//! `__forward_*` wrappers stay shared: they carry zero captures and their
//! cell is a spec-mandated singleton (cloning breaks `f === f`).

use std::collections::{HashMap, VecDeque};

use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check::Checker;
use crate::ssa_lower_generics_monomorph::{substitute_in_ann, substitute_in_stmt};

mod prune;
pub(crate) use prune::prune_unresolved_captures;

/// Clone every lifted closure the freshly-cloned spec body references.
///
/// Runs BEFORE the spec body's `check_stmt` (inside the caller's
/// swap-capture window): the clone decls join `owned_ast.stmts` and
/// every `Expr::Closure` site (spec body + clone bodies) is rewritten
/// to the clone names here, so the spec check's construction-site
/// `check_closure` — which resolves the body through `closure_sig`'s
/// `ast.stmts` walk — checks the CLONE bodies under the spec's scope.
/// That walk is the one place the clones' inner generic calls get
/// recorded (the captures aren't in scope for a bare top-level
/// re-check, so its records are unreliable), and lowering reads the
/// same fresh ExprIds the retargets then land on.
///
/// With `resets` (an any-widened clone) each closure clone resets the
/// slots it inferred from the widened parameters before that check.
///
/// Returns the original-name → clone-name map, whose keys the caller
/// feeds to the lower-side skip set, and the clones' id pairs. With
/// `carry` (a generic specialization) each clone carries its
/// speculative `__cm_` rewrites onto its own ids here, and the caller
/// restores the ones the spec check demotes
/// (`check_monomorph_clone_tables::check_clone`). A widened clone of a
/// plain function keeps them: its `any` parameter reaches a class
/// method through the rewrite's checked cast into the class's layout.
/// Lowering order is safe regardless of stmt position:
/// `partition_closure_decls` defers every closure body behind the
/// plain fns, so the spec's construction sites always lower first.
pub(crate) fn clone_spec_closures(
    c: &mut Checker,
    owned_ast: &mut Ast,
    (spec_suffix, spec_body_id_map): (&str, &[(ExprId, ExprId)]),
    (subst, carry): (&[(String, String)], bool),
    resets: Option<&crate::check_monomorph_any_widen::Resets>,
) -> (HashMap<String, String>, Vec<(ExprId, ExprId)>) {
    let mut rename: HashMap<String, String> = HashMap::new();
    let mut clone_ids: Vec<(ExprId, ExprId)> = Vec::new();
    let mut rewrite_sites: Vec<ExprId> = Vec::new();
    let mut queue: VecDeque<String> = VecDeque::new();

    collect_lifted_refs(
        owned_ast,
        spec_body_id_map,
        &mut queue,
        &mut rewrite_sites,
        &rename,
    );
    crate::check_monomorph_ctor_face::carry_sites(owned_ast, spec_body_id_map);

    while let Some(orig) = queue.pop_front() {
        if rename.contains_key(&orig) {
            continue;
        }
        let Some((params, return_type, body, is_generator, span)) =
            find_lifted_decl(owned_ast, &orig)
        else {
            // Not a lifted decl after all (e.g. resolved to something
            // without an `__env` head) — leave the reference shared.
            continue;
        };
        let clone_name = format!("{orig}{spec_suffix}");
        rename.insert(orig.clone(), clone_name.clone());

        let mut id_map: Vec<(ExprId, ExprId)> = Vec::new();
        let mut new_body: Vec<Stmt> = body
            .iter()
            .map(|s| crate::ssa_lower::deep_clone_stmt(owned_ast, &mut id_map, s))
            .collect();
        for s in new_body.iter_mut() {
            substitute_in_stmt(s, subst);
        }
        let mut new_params = params.clone();
        for p in new_params.iter_mut() {
            if let Some(ann) = &mut p.type_ann {
                *ann = substitute_in_ann(ann, subst);
            }
        }
        carry_tables(owned_ast, &mut id_map, carry);
        collect_lifted_refs(owned_ast, &id_map, &mut queue, &mut rewrite_sites, &rename);
        crate::check_monomorph_ctor_face::carry_sites(owned_ast, &id_map);
        // Name-keyed side tables must mirror BEFORE the clone checks:
        // `closure_argv_fns` shapes the closure's checker-facing type.
        mirror_name_keyed_tables(owned_ast, &orig, &clone_name);
        // So must the globals signature — `check_stmt_fn_decl`
        // resolves the fn type by name and SILENTLY skips the body on
        // a miss, which would leave the clone's inner generic calls
        // unrecorded (no retarget → "unknown function" at lower time;
        // the shadowing lookup-from-closure regression caught this).
        if let Some(t) = c.globals.get(&orig).cloned() {
            c.globals.insert(clone_name.clone(), t);
        }
        let mut return_type = return_type.as_ref().map(|rt| substitute_in_ann(rt, subst));
        // an any-widened clone's resets land before the check below,
        // which would otherwise read the original's inferred slots
        if let Some(r) = resets {
            r.apply(c, (&orig, &clone_name), &mut new_params, &mut return_type);
        }

        let clone_decl = Stmt::FnDecl {
            name: clone_name,
            type_params: Vec::new(),
            params: new_params,
            return_type,
            body: new_body,
            is_generator,
            span,
        };
        // Top-level re-check mirrors the original decl's pass-2 walk
        // (inference-only; captures aren't in scope at top level, so
        // diagnostics discard — the construction-site check under the
        // spec is the real record source).
        // The capture records of a closure built in this body go the
        // same way: a capture of a binding from the body's own
        // construction scope resolves nowhere here, and a record kept
        // from this walk would prune it (`unknown ident` at lower) and
        // overwrite the original closure's capture types.
        let builds_closures = id_map
            .iter()
            .any(|&(old, _)| matches!(owned_ast.get_expr(old), Expr::Closure { .. }));
        let saved_records =
            builds_closures.then(|| (c.unresolved_captures.clone(), c.closure_captures.clone()));
        let saved_error_count = c.errors.len();
        c.check_stmt(owned_ast, &clone_decl);
        c.errors.truncate(saved_error_count);
        if let Some((unresolved, captures)) = saved_records {
            c.unresolved_captures = unresolved;
            c.closure_captures = captures;
        }
        // Straight into the stmt list — `closure_sig` resolves clone
        // names against `ast.stmts` during the spec's own check.
        owned_ast.stmts.push(clone_decl);
        clone_ids.extend(id_map);
    }

    // Point every recorded `Expr::Closure` site (spec body + clone
    // bodies) at its clone before the spec check runs.
    for &eid in &rewrite_sites {
        if let Expr::Closure { fn_name, .. } = &mut owned_ast.exprs[eid.0 as usize]
            && let Some(clone_name) = rename.get(fn_name.as_str())
        {
            *fn_name = clone_name.clone();
        }
    }
    (rename, clone_ids)
}

/// Carry a closure clone's ExprId-keyed entries onto its ids: the
/// destructuring groups, the awaits and the packed rest calls, as the
/// spec body clone does (the remaining table sweep is a recorded
/// follow-up, kept identical for both clones), and with `carry` the
/// speculative rewrites.
fn carry_tables(owned_ast: &mut Ast, id_map: &mut Vec<(ExprId, ExprId)>, carry: bool) {
    crate::check_monomorph_clone_tables::carry_side_exprs(owned_ast, id_map);
    let id_map: &[(ExprId, ExprId)] = id_map;
    let groups: Vec<(ExprId, i64)> = (id_map.iter())
        .filter_map(|&(old, new)| owned_ast.ary_destr_groups.get(&old).map(|&n| (new, n)))
        .collect();
    owned_ast.ary_destr_groups.extend(groups);
    crate::check_monomorph_clone_tables::carry_awaits(owned_ast, id_map);
    crate::check_monomorph_clone_tables::carry_rest_packed(owned_ast, id_map);
    if carry {
        crate::check_monomorph_clone_tables::carry_speculative(owned_ast, id_map);
    }
}

/// Scan a deep-clone `id_map` for `Expr::Closure` references to
/// lifted decls: queue each name for cloning and record the CLONE-side
/// ExprId as a rewrite site. The old/new expr payloads are identical
/// at this point, so the original-side lookup answers for both.
fn collect_lifted_refs(
    ast: &Ast,
    id_map: &[(ExprId, ExprId)],
    queue: &mut VecDeque<String>,
    rewrite_sites: &mut Vec<ExprId>,
    rename: &HashMap<String, String>,
) {
    for &(old, new) in id_map {
        let Expr::Closure { fn_name, .. } = ast.get_expr(old) else {
            continue;
        };
        if crate::ast::is_shell(fn_name) {
            continue;
        }
        if !is_lifted_decl(ast, fn_name) {
            continue;
        }
        rewrite_sites.push(new);
        if !rename.contains_key(fn_name) {
            queue.push_back(fn_name.clone());
        }
    }
}

/// True iff `name` resolves to a top-level FnDecl whose first param is
/// `__env` (the lifted-closure body shape).
fn is_lifted_decl(ast: &Ast, name: &str) -> bool {
    ast.stmts.iter().any(|s| {
        matches!(s, Stmt::FnDecl { name: n, params, .. }
            if n == name && params.first().is_some_and(|p| p.name == "__env"))
    })
}

type LiftedDecl = (
    Vec<crate::ast::Param>,
    Option<String>,
    Vec<Stmt>,
    bool,
    crate::lexer::Span,
);

/// The lifted FnDecl's fields, cloned out so the arena can be mutated
/// while the body is walked.
fn find_lifted_decl(ast: &Ast, name: &str) -> Option<LiftedDecl> {
    ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl {
            name: n,
            params,
            return_type,
            body,
            is_generator,
            span,
            ..
        } if n == name && params.first().is_some_and(|p| p.name == "__env") => Some((
            params.clone(),
            return_type.clone(),
            body.clone(),
            *is_generator,
            *span,
        )),
        _ => None,
    })
}

/// Mirror every name-keyed AST side table entry from the original
/// lifted name onto the clone (no-op for tables the original isn't
/// in). These drive lower-side construction flags (`FLAG_FN_PROTO`,
/// `FLAG_FN_ASYNC`, receiver-first), the pass-2B `.name` registry,
/// and the checker's full-arguments value type.
pub(crate) fn mirror_name_keyed_tables(ast: &mut Ast, orig: &str, clone: &str) {
    if let Some(v) = ast.inferred_closure_params.get(orig).cloned() {
        ast.inferred_closure_params.insert(clone.to_string(), v);
    }
    if let Some(v) = ast.closure_self_names.get(orig).cloned() {
        ast.closure_self_names.insert(clone.to_string(), v);
    }
    // RFC 20260912 — a clone of a generator's iterator method reads
    // the same wrapper env: the checker seeds its scope and the
    // lowering emits its preamble from this entry.
    if let Some(v) = ast.gen_env_methods.get(orig).cloned() {
        ast.gen_env_methods.insert(clone.to_string(), v);
    }
    if let Some(v) = ast.closure_dstr_names.get(orig).cloned() {
        ast.closure_dstr_names.insert(clone.to_string(), v);
    }
    if ast.fnexpr_recv_fns.contains(orig) {
        ast.fnexpr_recv_fns.insert(clone.to_string());
    }
    if ast.closure_argv_fns.contains(orig) {
        ast.closure_argv_fns.insert(clone.to_string());
    }
    if ast.async_fns.contains(orig) {
        ast.async_fns.insert(clone.to_string());
    }
    if ast.async_ssa.fns.contains(orig) {
        ast.async_ssa.fns.insert(clone.to_string());
    }
    if ast.async_generator_fns.contains(orig) {
        ast.async_generator_fns.insert(clone.to_string());
    }
    if ast.fn_proto_fns.contains(orig) {
        ast.fn_proto_fns.insert(clone.to_string());
    }
    if ast.fn_async_value_fns.contains(orig) {
        ast.fn_async_value_fns.insert(clone.to_string());
    }
}
