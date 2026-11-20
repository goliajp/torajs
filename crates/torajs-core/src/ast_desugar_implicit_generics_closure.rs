//! The closure-shaped arms of
//! [`crate::ast_desugar_implicit_generics`] — split to this sibling
//! when the fall-through-return gate (rotation 272) pushed the main
//! file past the 500-line limit (the rotation-213 watch predicted
//! the move). Two arms + their shared seed-map builder, verbatim:
//!
//! - `desugar_closure_shape_fn` — `__env` / `__this`-first FnDecls
//!   (lifted arrows, forwarder shims, desugared class methods).
//! - `desugar_lifted_closure_fn` — `__closure_*` names without the
//!   `__env`-first shape.
//!
//! Both default un-annotated params to `any` and infer /
//! `any`-fallback the return type; callers live in the main file's
//! FnDecl loop and `preinfer_closure_sigs`.

mod receiver_fields;

use crate::ast::type_ann::{kw, marker};
pub(crate) use receiver_fields::receiver_field_rows;
use receiver_fields::receiver_fields_of;

use crate::ast::{
    AstExprsView, Param, PropKey, Stmt, body_has_value_return, body_never_completes,
    infer_return_ann, infer_return_ann_seeded,
};
use crate::ast_desugar_implicit_generics::is_synth_closure_name;

/// Main-loop closure-shape arm — a fn whose first param is `__env` /
/// `__this`. Both synth closure namespaces (`__closure_*` lifted
/// arrows AND `__forward_*` fn-to-closure shims) are `__env`-first
/// closure shapes; the forwarder clones its target's params verbatim,
/// so an untyped-param user fn (`function g(n) {}`) taken as a value
/// used to reach build_fn_type with `n` unannotated and reject the
/// whole program. Return-type inference seeds from the construction
/// site's capture snapshot (`seeded_binds_for`).
// per-fn fields plus disjoint borrows of separate Ast side tables
#[allow(clippy::too_many_arguments)]
pub(crate) fn desugar_closure_shape_fn(
    first_kind: Option<&str>,
    name: &str,
    params: &mut [Param],
    return_type: &mut Option<String>,
    body: &[Stmt],
    ast_exprs_view: AstExprsView,
    outer_binds: &std::collections::HashMap<String, String>,
    cap_anns: &std::collections::HashMap<String, std::collections::HashMap<String, String>>,
    receiver_fields: &std::collections::HashMap<String, Vec<(PropKey, String)>>,
    type_seeds: &std::collections::HashMap<String, String>,
    fn_sigs: &mut std::collections::HashMap<String, String>,
) {
    if (first_kind == Some("__env") && is_synth_closure_name(name)) || first_kind == Some("__this")
    {
        // `__this`-first = desugared class methods (incl. synthesized
        // `__param_destr_N` holders) + bind_this_param-promoted fns —
        // implicit-any surfaces per TS noImplicitAny=false.
        for p in params.iter_mut().skip(1) {
            if p.type_ann.is_none() {
                p.type_ann = Some(kw::any());
            }
        }
    }
    if first_kind == Some("__env") && return_type.is_none() && body_has_value_return(body) {
        let seeded = seeded_binds_for(name, outer_binds, cap_anns, type_seeds);
        if let Some(inferred) =
            infer_return_ann_seeded(ast_exprs_view, body, params, &seeded, fn_sigs)
        {
            // A forwarder's body is one call to its target; when the
            // target is auto-generic and returns an object literal
            // over a parameter, the sniff answers the TEMPLATE's
            // spelling (`__inlobj(many:__T1|few:string)`), and no
            // instantiation ever binds `__T1` for a closure-shaped
            // decl — the checker rejects the face ("unknown return
            // type"). The `any` floor the other arms take is the
            // right answer here too: the forwarding call boxes.
            *return_type = Some(
                if is_synth_closure_name(name)
                    && crate::ast::implicit_generics_infer::mentions_typevar(&inferred)
                {
                    kw::any()
                } else {
                    inferred
                },
            );
        } else if is_synth_closure_name(name) {
            // RC-4 — a value return the static sniff can't
            // type (any-param method call / any arith) must
            // not silently become Void: the callee then
            // DROPPED its return value and every call read 0.
            // Fall back to `any`, mirroring the param default.
            *return_type = Some(kw::any());
        }
    }
    // tsc types a lifted arrow / fn expression whose every path
    // throws as `() => never`; declarations never reach this arm and
    // keep `void`. Async forms already carry `Promise<…>` here, and a
    // generator body is a returning factory by now.
    if first_kind == Some("__env")
        && name.starts_with("__closure_")
        && return_type.is_none()
        && body_never_completes(body)
    {
        *return_type = Some(kw::never());
    }
    if first_kind == Some("__this") && return_type.is_none() && body_has_value_return(body) {
        let mut seeded = seeded_binds_for(name, outer_binds, cap_anns, type_seeds);
        // r502 — the receiver's declared fields, so `return this.v`
        // types as `v` does (TS infers a method's return from its
        // body; the class row is the environment the shape grammar
        // lacked). Only for a body that cannot fall off its end: a
        // reachable fall-through answers `undefined`, which a scalar
        // slot cannot spell (the fn-decl arm's SIGTRAP lesson) — that
        // shape keeps taking the `any` floor below. A generic
        // receiver's field anns name its type params, meaningless
        // as a return ann; an exotic-parent receiver is `any`.
        if crate::ast::body_always_terminates(body)
            && let Some(fields) = receiver_fields_of(params, receiver_fields)
        {
            // Seeds are keyed by the `this.<field>` Member spelling,
            // which only an identifier-shaped key can have.
            for (field, ann) in fields {
                if let Some(f) = field.as_str() {
                    seeded.insert(format!("this.{f}"), ann.clone());
                }
            }
        }
        if let Some(inferred) =
            infer_return_ann_seeded(ast_exprs_view, body, params, &seeded, fn_sigs)
        {
            // r502 — publish it the way the fn-decl arm does, so a
            // method emitted later in source order (a subclass's
            // `total() { return this.sum() + this.w }` — the call is
            // already spelled `__cm_<Owner>__sum`) can sniff the call.
            if !inferred.starts_with("__T") {
                fn_sigs.insert(name.to_string(), inferred.clone());
            }
            *return_type = Some(inferred);
        } else {
            // The same fallback the other two arms take, for the same
            // reason — this arm is the one that never got it. The sniff
            // is a shape grammar with no type environment past the param
            // annotations, so a field read off the receiver defeats it:
            // `class C { v = 5; read() { return this.v; } }` left the
            // return None, and the checker then expected Void and
            // rejected the method. Reading a field is most of what
            // methods do, so the arm without the fallback was turning
            // away a large share of ordinary classes.
            //
            // `any` is the floor, not the goal — the receiver's class
            // does know `v: number`, and teaching the sniff to read it
            // would keep the method on the typed lane instead of boxing
            // every return. That is additive; this restores the
            // programs, it does not settle their representation.
            *return_type = Some(kw::any());
        }
    }
}

/// Main-loop lifted-closure arm (`__closure_*` name without the
/// `__env`-first shape) — default un-annotated params to `any` and
/// infer / `any`-fallback the return type.
pub(crate) fn desugar_lifted_closure_fn(
    params: &mut [Param],
    return_type: &mut Option<String>,
    body: &[Stmt],
    ast_exprs_view: AstExprsView,
    fn_sigs: &std::collections::HashMap<String, String>,
) {
    for p in params.iter_mut() {
        if p.type_ann.is_none() && p.name != "__env" && p.name != "__this" {
            p.type_ann = Some(kw::any());
        }
    }
    if return_type.is_none() && body_has_value_return(body) {
        if let Some(inferred) = infer_return_ann(ast_exprs_view, body, params, fn_sigs) {
            *return_type = Some(inferred);
        } else {
            // RC-4 — un-typeable value return falls back to
            // `any` instead of Void (see the __env arm above).
            *return_type = Some(kw::any());
        }
    }
}

/// Seed map for one closure's return-ann sniff: the construction-site
/// capture snapshot overlays the program-wide by-name fallback, and
/// the named object types ride along so a field read off a parameter
/// of one types (`object_type_seeds`).
/// Also consumed by the main file's `preinfer_closure_sigs`.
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
pub(crate) fn preinfer_closure_sigs(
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
            let inferred = if has_env {
                let seeded = seeded_binds_for(name, outer_binds, cap_anns, type_seeds);
                infer_return_ann_seeded(exprs, body, params, &seeded, fn_sigs)
            } else {
                infer_return_ann(exprs, body, params, fn_sigs)
            };
            if let Some(ann) = inferred {
                let twin = crate::ast::desugar_generators_any_twin::twin_ret_ann(
                    twin_requests,
                    name,
                    &ann,
                );
                *return_type = Some(twin.unwrap_or(ann));
            } else {
                // RC-4 — un-typeable value return falls back to `any`
                // instead of Void (dropped return, every call read 0).
                *return_type = Some(kw::any());
            }
        }
    }
    for stmt in stmts.iter() {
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
        if !is_synth_closure_name(name) {
            continue;
        }
        let ret = match return_type {
            Some(rt) => rt.clone(),
            None if !body_has_value_return(body) => kw::void(),
            None => continue,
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
                name.clone(),
                crate::ast::type_ann::fnsig::fn_type_ann(
                    "__fn",
                    &marker::rest(kw::ANY_ARRAY),
                    &ret,
                ),
            );
            continue;
        }
        let mut param_anns: Vec<String> = Vec::with_capacity(params.len());
        let mut complete = true;
        for p in params.iter().filter(|p| p.name != "__env") {
            match &p.type_ann {
                Some(a) => param_anns.push(a.clone()),
                None => {
                    complete = false;
                    break;
                }
            }
        }
        if complete {
            fn_sigs.insert(
                name.clone(),
                crate::ast::type_ann::fnsig::fn_type_ann("__fn", &param_anns.join("|"), &ret),
            );
        }
    }
}
