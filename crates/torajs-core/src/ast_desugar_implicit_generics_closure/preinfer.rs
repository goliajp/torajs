//! The lifted closures' signatures, inferred and published before the
//! main loop reaches any user fn, and the seed map each closure's
//! return sniff reads.

use std::collections::{HashMap, HashSet};

use crate::ast::type_ann::{kw, marker};
use crate::ast::{
    AstExprsView, ExprId, Param, Stmt, body_has_value_return, collect_outer_binds,
    infer_return_ann, infer_return_ann_seeded,
};
use crate::ast_desugar_implicit_generics::is_synth_closure_name;

/// The by-name bind table, the construction-site snapshots and the
/// lifted closures' published sigs, in the order the main loop needs
/// them.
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
) -> (HashMap<String, String>, crate::ast::SiteAnns) {
    let mut outer_binds = std::collections::HashMap::new();
    collect_outer_binds(stmts, ast_exprs_view, fn_sigs, &mut outer_binds);

    // Construction-site annotation snapshots (closure_capture_anns) —
    // the return-ann sniff resolves a closure's captured idents (and
    // objlit_nominal a method-carrying literal's data-field idents)
    // against the scope of the construction site, falling back to the
    // program-wide by-name `outer_binds` only on snapshot misses. Two
    // same-named params in unrelated fns used to race on last-seen
    // insertion order and flip the sniffed ann (`any` / `string`),
    // drifting the closure ABI / `__ObjLit%n` layout away from the
    // real value repr (tasks/2026-07-18 num-width Captured-broadcast
    // poison).
    let site_anns: crate::ast::SiteAnns = crate::ast::collect_closure_capture_anns(
        stmts,
        ast_exprs_view,
        fn_sigs,
        objlit_method_exprs,
        fn_expr_exprs,
    );
    let cap_anns = &site_anns.closures;

    // RFC 20260704 C4+ (chunk 522) — pre-infer the lifted-closure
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
    preinfer_closure_sigs(
        stmts,
        ast_exprs_view,
        &outer_binds,
        cap_anns,
        closure_argv_fns,
        type_seeds,
        fn_sigs,
        recompile_requests,
    );
    (outer_binds, site_anns)
}

/// Seed map for one closure's return-ann sniff: the construction-site
/// capture snapshot overlays the program-wide by-name fallback, and
/// the named object types ride along so a field read off a parameter
/// of one types (`object_type_seeds`).
/// Also consumed by `preinfer_closure_sigs`.
pub(crate) fn seeded_binds_for(
    name: &str,
    outer_binds: &std::collections::HashMap<String, String>,
    cap_anns: &std::collections::HashMap<String, std::collections::HashMap<String, String>>,
    type_seeds: &std::collections::HashMap<String, String>,
) -> std::collections::HashMap<String, String> {
    let mut merged = outer_binds.clone();
    merged.extend(type_seeds.iter().map(|(k, v)| (k.clone(), v.clone())));
    if let Some(snap) = cap_anns.get(name) {
        merged.extend(snap.iter().map(|(k, v)| (k.clone(), v.clone())));
    }
    merged
}

// each argument is a separate table of the program the sniff reads
#[allow(clippy::too_many_arguments)]
fn preinfer_closure_sigs(
    stmts: &mut [Stmt],
    exprs: AstExprsView,
    outer_binds: &std::collections::HashMap<String, String>,
    cap_anns: &std::collections::HashMap<String, std::collections::HashMap<String, String>>,
    argv_fns: &std::collections::HashSet<String>,
    type_seeds: &std::collections::HashMap<String, String>,
    fn_sigs: &mut std::collections::HashMap<String, String>,
    twin_requests: &std::collections::HashSet<String>,
) {
    for stmt in stmts.iter_mut() {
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
            let seeded = has_env.then(|| seeded_binds_for(name, outer_binds, cap_anns, type_seeds));
            let sniff = (exprs, &*fn_sigs, twin_requests);
            *return_type = Some(closure_ret(name, params, body, seeded.as_ref(), sniff));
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
}

/// The return a lifted closure's body sniffs to, the `any` floor when
/// the sniff cannot name it.
/// A closure with captures reads them through `seeded`.
fn closure_ret(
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
fn publish_closure_sig(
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
    // r454 — an argv-face member's real head is the boxed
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
        match &p.type_ann {
            Some(a) => param_anns.push(a.clone()),
            None => return,
        }
    }
    fn_sigs.insert(
        name.to_string(),
        crate::ast::type_ann::fnsig::fn_type_ann("__fn", &param_anns.join("|"), &ret),
    );
}
