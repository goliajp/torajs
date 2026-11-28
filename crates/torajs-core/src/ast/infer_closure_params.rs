//! Backward inference of anonymous-closure param/return type annotations
//! from the call site that consumes them.
//!
//! RFC 20260705 chunk 554 — two contextual-typing extensions:
//! - **chained receivers**: `b.reverse().sort((x, y) => x - y)` — the
//!   receiver walks through identity-preserving Array methods
//!   (reverse / toReversed / sort / toSorted / fill / copyWithin /
//!   with / slice / filter / concat) back to the root binding's
//!   annotation instead of preinferring `(any, any)`.
//! - **user-fn callee hints**: `apply((n) => n + 1, 41)` — a
//!   `__fn(P|..)->(R)`-annotated param at a closure arg position
//!   projects its spellings onto the lifted closure's params/ret.

use super::infer_closure_params_apply::{Seeds, apply_closure_ann_updates};
use super::infer_closure_params_helpers::{collect_fn_decl_metadata, seed_let_ann_hints};
use super::infer_closure_params_hof::apply_hof_param_only_arm;
use super::infer_closure_typevars::apply_user_fn_callee_hint;
use super::type_ann::array::suffix_array_elem;
use super::written_call::{detached_originals, written_member_call};
use super::{Ast, Expr, ExprId};

mod receiver_arms;
mod replace_cb;
use receiver_arms::seed_receiver_arms;
mod ann_scopes;
mod ann_table;
pub(super) use ann_scopes::{AnnScopes, Anns, Collisions, module_and_scopes};
use ann_table::build_ann_table;
mod sole_bindings;
pub(super) use sole_bindings::SoleBindings;
mod executor_cb;
use super::infer_closure_params_promise::{PromiseTables, seed_then_catch_params};
use crate::ast_desugar_builtin_new::promise::context::executor_helper;
use executor_cb::seed_executor_params;
mod class_method;
pub(super) use class_method::{class_method_ret, class_type, fn_class_ret, own_method_fn};
mod method_cb;
use method_cb::{MethodSite, seed_face_params, seed_method_cb_anns};
mod known_callee;
mod lit_ann;
pub(super) use lit_ann::infer_lit_ann;
mod receiver_ann;
pub(super) use receiver_ann::resolve_receiver_ann;

/// The two kinds of argument a call site can type: the lifted closures
/// among its arguments, paired with their positions, and whether any
/// argument is a container literal.
///
/// A closure argument arrives in either post-lift shape —
/// `Expr::Closure { fn_name }` when the arrow captured something, a
/// bare ident at the lifted FnDecl when it did not — and both have to
/// be probed. A container literal is interesting for the same reason a
/// bare arrow is: the arrows inside it take the type the position
/// declares.
fn classify_call_args(ast: &Ast, args: &[ExprId]) -> (Vec<(usize, String)>, bool) {
    let mut closure_args: Vec<(usize, String)> = Vec::new();
    let mut has_container_arg = false;
    for (i, a) in args.iter().enumerate() {
        if let Some(fn_name) = super::infer_closure_lets::lifted_closure_name(ast, *a) {
            closure_args.push((i, fn_name));
        } else if matches!(ast.get_expr(*a), Expr::Array(_) | Expr::ObjectLit { .. }) {
            has_container_arg = true;
        }
    }
    (closure_args, has_container_arg)
}

/// Backward-infer the param type annotations of anonymous arrow
/// closures from the call site that consumes them. Runs after
/// `lift_arrow_fns` so each arrow is now a top-level FnDecl named
/// `__closure_<N>`; un-annotated params would later trip
/// `build_fn_type` with "parameter `a` requires a type annotation".
///
/// Inference rules (narrow MVP):
///   - Look for `Expr::Call { callee = Member(obj, method), args }`.
///   - For each arg that is an `Expr::Closure { fn_name }` with a
///     lifted FnDecl whose params lack annotations, look up the
///     receiver's type via the surrounding fn's let-decls + params.
///   - If the receiver type is `T[]` and the method is one of the
///     known callback-bearing Array methods (`sort` / `map` /
///     `filter` / `reduce` / `forEach` / `find` / `findIndex` /
///     `findLast` / `findLastIndex` / `some` / `every` / `flatMap`),
///     write the inferred per-position type annotations into the
///     lifted FnDecl.
///
/// Anything outside this rule (callbacks on non-Array receivers,
/// callbacks on un-annotated locals, etc.) keeps requiring explicit
/// type annotations.
pub fn infer_anonymous_closure_params(ast: &mut Ast) {
    use std::collections::HashMap;

    // before the first reader of a bound regex's pattern: the replace
    // callback seeds below
    super::regex_reinit::settle(ast);

    let (fn_param_pos_anns, fn_type_params, fn_user_param_count, fn_ret_anns) =
        collect_fn_decl_metadata(ast);
    // walked on the first site that asks, not for every program
    let mut lazy = sole_bindings::Lazy::default();
    let (ann_scopes, closure_let_hints) = build_ann_table(ast, &fn_ret_anns, &mut lazy);

    let mut seeds = Seeds::default();

    // `const g: (n: number) => number = (n) => n` — the binding's target
    // type contextually types the arrow, exactly as at a call-arg
    // position (chunk-554's user-fn callee hint, on a let instead).
    // Seeded first so a call-site hint, which knows more about the
    // actual arguments, can still overwrite it.
    seed_let_ann_hints(ast, &closure_let_hints, &mut seeds.updates);

    let param_callee_anns: HashMap<ExprId, Vec<Option<String>>> =
        crate::ast_closure_param_tag_axes::param_callee_calls(ast)
            .into_iter()
            .map(|(_, call, segs)| (call, segs.into_iter().map(Some).collect()))
            .collect();

    let this_anns = super::infer_closure_this_scope::this_anns_by_call(ast);
    // a call the class desugar rewrote by name is read once, at the
    // rewritten node, as the member call it was written as
    let detached = detached_originals(ast);
    let n = ast.exprs.len();
    for i in 0..n {
        let call = ExprId(i as u32);
        let Expr::Call { callee, args } = &ast.exprs[i] else {
            continue;
        };
        if detached.contains(&call) {
            continue;
        }
        let callee = *callee;
        let written = written_member_call(ast, call).map(|w| {
            (
                w.recv,
                w.method.to_string(),
                w.args.to_vec(),
                w.face.map(str::to_string),
            )
        });
        let args = match &written {
            Some((_, _, user_args, _)) => user_args.clone(),
            None => args.clone(),
        };
        let (closure_args, has_container_arg) = classify_call_args(ast, &args);
        if closure_args.is_empty() && !has_container_arg {
            continue;
        }
        let Some((obj, name, face)) = written.map(|(o, m, _, f)| (o, m, f)) else {
            // User-fn callee: the callee's fn-typed param at a closure
            // arg position hints the lifted closure
            // (`apply_user_fn_callee_hint`).
            let Expr::Ident(fname) = ast.get_expr(callee) else {
                continue;
            };
            if executor_helper(fname).is_some() {
                let counts = &fn_user_param_count;
                let ctx = lazy.executor_contexts(ast);
                seed_executor_params(call, &closure_args, ctx, counts, &mut seeds.param_only);
                continue;
            }
            // a fn-typed param of the function the call sits in shadows
            // any top-level function of that name
            let (own, no_tps);
            let (pos_anns, tps) = match param_callee_anns.get(&call) {
                Some(anns) => {
                    own = HashMap::from([(fname.clone(), anns.clone())]);
                    no_tps = HashMap::new();
                    (&own, &no_tps)
                }
                None => fn_param_pos_anns.at(call, &fn_type_params),
            };
            if let Some(callee_anns) = pos_anns.get(fname) {
                apply_user_fn_callee_hint(
                    ast,
                    (call, Some(ann_scopes.at(ast, call))),
                    &args,
                    &closure_args,
                    callee_anns,
                    tps.get(fname).map(Vec::as_slice),
                    seeds.hint_sinks(),
                );
            }
            continue;
        };
        let site_anns = ann_scopes.at(ast, call);
        // `(o.m as F)(cb)`: the arguments are typed against `F`
        if let Some(face) = face {
            let site = (call, site_anns, &args[..], &closure_args[..]);
            seed_face_params(ast, site, &face, seeds.hint_sinks());
            continue;
        }
        let this_ann = this_anns.get(&call).map(String::as_str);
        let obj_ann = resolve_receiver_ann(ast, obj, site_anns, this_ann);
        // a class's own `then` / `catch` is a method like any other
        let on_class = obj_ann
            .as_deref()
            .is_some_and(|a| class_type(ast, a).is_some());
        if matches!(name.as_str(), "then" | "catch") && !on_class {
            let tables = PromiseTables::new(&ann_scopes, &fn_ret_anns, lazy.sole(ast));
            let (counts, sink) = (&fn_user_param_count, &mut seeds.param_only);
            seed_then_catch_params(ast, obj, &name, &tables, &closure_args, counts, sink);
            continue;
        }
        // what no container arm below answers is a call of the method
        // the receiver's type declares
        let site = MethodSite::new(
            (call, site_anns, &ann_scopes),
            obj,
            &name,
            &args,
            &closure_args,
        );
        let Some(ann) = obj_ann else {
            seed_method_cb_anns(ast, &site, None, lazy.sole(ast), seeds.hint_sinks());
            continue;
        };
        if seed_receiver_arms(
            ast,
            (&ann, &name),
            (&args, &closure_args),
            &fn_user_param_count,
            &mut seeds.updates,
        ) {
            continue;
        }
        // Only handle T[] receivers for the known Array methods. An
        // `Array<T>` receiver's callbacks keep their `any` params: a
        // typed callback calls the elements through the declared
        // element type, and an element stored from a function value of
        // another face (`any` return) is not reabstracted on the way
        // in, so the typed call would read it wrong.
        let Some(elem_ann) = suffix_array_elem(&ann) else {
            seed_method_cb_anns(ast, &site, Some(&ann), lazy.sole(ast), seeds.hint_sinks());
            continue;
        };
        let elem_ann = elem_ann.to_string();
        if apply_hof_param_only_arm(
            ast,
            &name,
            &args,
            &closure_args,
            &elem_ann,
            ann_scopes.at(ast, call),
            &fn_user_param_count,
            &mut seeds.param_only,
            &mut seeds.view_promotes,
        ) {
            continue;
        }
        let expected = super::infer_closure_params_helpers::hof_expected_anns(&name, &elem_ann);
        let Some(expected) = expected else { continue };
        for (_arg_idx, fn_name) in &closure_args {
            seeds.updates.insert(fn_name.clone(), expected.clone());
            if !matches!(name.as_str(), "sort" | "toSorted") {
                seeds
                    .view_promotes
                    .insert(fn_name.clone(), (2, elem_ann.clone()));
            }
        }
    }

    known_callee::seed_known_callee_params(ast, lazy.sole(ast), &mut seeds.param_only);
    apply_closure_ann_updates(ast, &seeds);
}
