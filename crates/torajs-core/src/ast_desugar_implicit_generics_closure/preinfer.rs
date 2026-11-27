//! The lifted closures' signatures, inferred and published before the
//! main loop reaches any user fn, and the seed map each closure's
//! return sniff reads. The `resnap` sibling re-infers the closures
//! whose captures the first snapshot could not name.

use std::collections::{HashMap, HashSet};

use crate::ast::type_ann::{kw, marker};
use crate::ast::{
    AstExprsView, ExprId, Param, SiteAnns, Stmt, body_has_value_return,
    collect_closure_capture_anns, infer_return_ann, infer_return_ann_seeded,
};
use crate::ast_desugar_implicit_generics::is_synth_closure_name;

/// The construction-site snapshots and the lifted closures' published
/// sigs, in the order the main loop needs them, with how many further
/// snapshots the closures whose captures the first one missed took.
// each argument is a separate table of the program the sniff reads
#[allow(clippy::too_many_arguments)]
pub(crate) fn closure_sites_and_sigs(
    stmts: &mut [Stmt],
    ast_exprs_view: AstExprsView,
    fn_sigs: &mut HashMap<String, String>,
    objlit_method_exprs: &HashSet<ExprId>,
    fn_expr_exprs: &HashSet<ExprId>,
    closure_argv_fns: &HashSet<String>,
    type_seeds: &HashMap<String, String>,
    recompile_requests: &HashSet<String>,
) -> (SiteAnns, usize) {
    // Construction-site annotation snapshots (closure_capture_anns) —
    // the return-ann sniff resolves a closure's captured idents (and
    // objlit_nominal a method-carrying literal's data-field idents)
    // against the scope of the construction site; a capture the
    // snapshot cannot name is unknown, never another scope's binding
    // of the name. Two same-named params in unrelated fns used to race
    // on last-seen insertion order through a by-name table and flip
    // the sniffed ann, drifting the closure ABI / `__ObjLit%n` layout
    // away from the real value repr.
    let snapshot = |stmts: &[Stmt], fn_sigs: &HashMap<String, String>| {
        collect_closure_capture_anns(
            stmts,
            ast_exprs_view,
            fn_sigs,
            objlit_method_exprs,
            fn_expr_exprs,
        )
    };
    let mut site = snapshot(stmts, fn_sigs);

    // Pre-infer the lifted-closure
    // signatures so a closure-typed local can bubble out of a fn as
    // its return type. The main loop below visits stmts in source
    // order and the lifted `__closure_*` decls sit at the tail, so a
    // user fn returning a closure local (`const g = (x) => ...;
    // return g`) was inferred BEFORE the closure's own return type
    // existed — the Ident lookup missed and the fn stayed Void.
    // Running the closure branches first (identical, idempotent
    // logic) + publishing each closure's full `__fn(P|..)->(R)` ann
    // under its reserved `__closure_*` name lets
    // `infer_expr_ann_with`'s Expr::Closure arm answer fn-shaped
    // anns; `parse_type` maps `__fn` to FnSig and `effective_ret_ty`
    // upgrades to Closure where the body returns closure values.
    let sniff = (ast_exprs_view, type_seeds, recompile_requests);
    let inferred = preinfer_closure_sigs(stmts, &site, closure_argv_fns, sniff, fn_sigs);
    let tables = (closure_argv_fns, fn_expr_exprs, sniff);
    let rounds = super::resnap::resnap(stmts, &inferred, &mut site, snapshot, tables, fn_sigs);
    (site, rounds)
}

/// Seed map for one closure's return-ann sniff: the top-level binds
/// under the construction-site capture snapshot, and the named object
/// types ride along so a field read off a parameter of one types
/// (`object_type_seeds`). A capture the snapshot does not name leaves
/// the map: it is the enclosing scope's binding, unknown there, so a
/// top-level binding of the name does not answer for it.
pub(crate) fn seeded_binds_for(
    name: &str,
    params: &[Param],
    (top_binds, cap_anns, type_seeds): Seeds,
) -> HashMap<String, String> {
    let mut merged = top_binds.clone();
    merged.extend(type_seeds.iter().map(|(k, v)| (k.clone(), v.clone())));
    let snap = cap_anns.get(name);
    if let Some(snap) = snap {
        merged.extend(snap.iter().map(|(k, v)| (k.clone(), v.clone())));
    }
    for c in env_caps(params) {
        if snap.is_none_or(|s| !s.contains_key(c)) {
            merged.remove(c);
        }
    }
    merged
}

/// The tables a closure's seed map is built from: the top-level binds,
/// the capture snapshots, the named object types.
pub(crate) type Seeds<'s> = (
    &'s HashMap<String, String>,
    &'s HashMap<String, HashMap<String, String>>,
    &'s HashMap<String, String>,
);

/// The names a closure's `__env(..)` parameter lists.
pub(super) fn env_caps(params: &[Param]) -> impl Iterator<Item = &str> {
    (params.first().and_then(|p| p.type_ann.as_deref()))
        .and_then(marker::env_caps)
        .into_iter()
        .flat_map(|c| c.split('|'))
        .filter(|c| !c.is_empty())
}

/// Infer every lifted closure's return, then publish every synth
/// closure's sig; answers the closures with captures whose return the
/// sniff inferred, by statement index.
fn preinfer_closure_sigs(
    stmts: &mut [Stmt],
    site: &SiteAnns,
    argv_fns: &HashSet<String>,
    (exprs, type_seeds, twin_requests): Sniff,
    fn_sigs: &mut HashMap<String, String>,
) -> Vec<usize> {
    let mut inferred = Vec::new();
    for (i, stmt) in stmts.iter_mut().enumerate() {
        let Stmt::FnDecl {
            name,
            params,
            return_type,
            body,
            ..
        } = stmt
        else {
            continue;
        };
        if !name.starts_with("__closure_") {
            continue;
        }
        for p in params.iter_mut() {
            if p.type_ann.is_none() && p.name != "__env" && p.name != "__this" {
                p.type_ann = Some(kw::any());
            }
        }
        if return_type.is_none() && body_has_value_return(body) {
            let has_env = params.first().is_some_and(|p| p.name == "__env");
            let seeds = (&site.top, &site.closures, type_seeds);
            let seeded = has_env.then(|| seeded_binds_for(name, params, seeds));
            let sniff = (exprs, &*fn_sigs, twin_requests);
            *return_type = Some(closure_ret(name, params, body, seeded.as_ref(), sniff));
            if has_env {
                inferred.push(i);
            }
        }
    }
    for stmt in stmts.iter() {
        if let Stmt::FnDecl {
            name,
            params,
            return_type,
            body,
            ..
        } = stmt
        {
            publish_closure_sig(name, params, return_type, body, argv_fns, fn_sigs);
        }
    }
    inferred
}

/// The expressions, the named object types and the twin-call requests
/// a closure's return sniff reads.
pub(super) type Sniff<'s> = (
    AstExprsView<'s>,
    &'s HashMap<String, String>,
    &'s HashSet<String>,
);

/// The return a lifted closure's body sniffs to, the `any` floor when
/// the sniff cannot name it.
/// A closure with captures reads them through `seeded`.
pub(super) fn closure_ret(
    name: &str,
    params: &[Param],
    body: &[Stmt],
    seeded: Option<&HashMap<String, String>>,
    (exprs, fn_sigs, twin_requests): (AstExprsView, &HashMap<String, String>, &HashSet<String>),
) -> String {
    let inferred = match seeded {
        Some(seeded) => infer_return_ann_seeded(exprs, body, params, seeded, fn_sigs),
        None => infer_return_ann(exprs, body, params, fn_sigs),
    };
    if let Some(ann) = inferred {
        let twin = crate::ast::desugar_generators_any_twin::twin_ret_ann(twin_requests, name, &ann);
        twin.unwrap_or(ann)
    } else {
        // RC-4 — un-typeable value return falls back to `any`
        // instead of Void (dropped return, every call read 0).
        kw::any()
    }
}

/// Publish a synth closure's full `__fn(P|..)->(R)` ann under its
/// reserved name.
pub(super) fn publish_closure_sig(
    name: &str,
    params: &[Param],
    return_type: &Option<String>,
    body: &[Stmt],
    argv_fns: &HashSet<String>,
    fn_sigs: &mut HashMap<String, String>,
) {
    if !is_synth_closure_name(name) {
        return;
    }
    let ret = match return_type {
        Some(rt) => rt.clone(),
        None if !body_has_value_return(body) => kw::void(),
        None => return,
    };
    // An argv-face member's real head is the boxed
    // `[__torajs_argv, …]` shape; walking its params would stamp
    // the opaque `__argvptr()` into every inferred ann that
    // carries this sig (an enclosing fn returning the closure
    // most of all). Publish the same rest-tail spelling the
    // checker gives the closure VALUE, so consumers route the
    // variadic boxed lane.
    if argv_fns.contains(name) {
        fn_sigs.insert(
            name.to_string(),
            crate::ast::type_ann::fnsig::fn_type_ann("__fn", &marker::rest(kw::ANY_ARRAY), &ret),
        );
        return;
    }
    let mut param_anns: Vec<String> = Vec::with_capacity(params.len());
    for p in params.iter().filter(|p| p.name != "__env") {
        // a rest parameter's ann is its array spelling; without the
        // `__rest(..)` marker the sig reads as one array parameter, and
        // a closure returning this one is typed against a signature the
        // checker's own view of the value (`Rest`) does not match
        match &p.type_ann {
            Some(a) if p.is_rest => param_anns.push(marker::rest(a)),
            Some(a) => param_anns.push(a.clone()),
            None => return,
        }
    }
    fn_sigs.insert(
        name.to_string(),
        crate::ast::type_ann::fnsig::fn_type_ann("__fn", &param_anns.join("|"), &ret),
    );
}
