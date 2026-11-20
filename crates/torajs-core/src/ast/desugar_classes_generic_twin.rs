//! RFC 20260804-method-rebind-generic-body blade 2 — mint the
//! receiver-polymorphic twin `__cmany_<C>__<m>` beside each
//! `__cm_<C>__<m>` instance method whose body reads its receiver.
//!
//! The mono body reads `__this` at static class offsets, which is
//! only sound when the receiver really is a `C` (direct calls,
//! vtable dispatch). A method VALUE that escaped into the any world
//! can be re-bound onto anything (`c.getM().call({v: 42})` —
//! §10.2.1.2 OrdinaryCallBindThis), so the boxed adapter (blade 3)
//! guards on the receiver's `class_tag@+8` and routes a foreign
//! receiver here: same source body, every param (receiver included)
//! typed `any`, so member reads lower through the any-member lane
//! (GetV — reflection reads on a `Tag::Obj`, dynobj reads on a
//! DynObj) instead of baked offsets.
//!
//! A receiver-free body (no `Expr::This` / `Ident("__this")` among the
//! cloned nodes) runs correctly under any receiver, and keeps the
//! direct-mono dispatch alone unless it reads `arguments` (the twin, on
//! the argv face, hosts every boxed call passing another count) or
//! declares a slot a call through `any` may hand what it cannot hold.
//! A plain method's twin for such slots alone is minted after the
//! check, behind a call that may hand them over ([`deferred`]).
//!
//! A dropped mint (or one a static call no restore entry answers
//! drops, `restore_dynamic_calls`) neutralizes its cloned subtree to
//! `Expr::Uninit` leaves: whole-arena walks see unreferenced nodes too,
//! and `lift_arrow_fns` lifted a stranded cloned ArrowFn into a
//! `__closure_N` whose construction site never lowers.

use super::ast_def::Ast;
use super::clone_body::BodyCloner;
use super::desugar_classes_ctor_twin::has_lossy_param;
use super::expr::{Expr, Param};
use super::stmt::Stmt;
use crate::ast::type_ann::kw;
use crate::check_pipeline::TypeAliasTables;

mod deferred;
mod static_reach;
mod static_twin;
pub(crate) use static_reach::StaticReach;
pub(in crate::ast) use static_twin::mint_static_generic_twin;
pub(in crate::ast) mod nested_params;
mod super_site;
pub(crate) use super_site::{SuperFace, SuperStaticSite, SuperStaticSites};

/// The desugared method a twin is minted from.
pub(in crate::ast) struct TwinSource<'s> {
    pub(in crate::ast) mono_name: &'s str,
    pub(in crate::ast) params: &'s [Param],
    pub(in crate::ast) body: &'s [Stmt],
    pub(in crate::ast) type_params: &'s [String],
    pub(in crate::ast) span: crate::lexer::Span,
    /// The member's key, for a plain method (no accessor, no async body).
    pub(in crate::ast) key: Option<&'s super::PropKey>,
}

pub(in crate::ast) fn mint_generic_twin(
    ast: &mut Ast,
    tables: &TypeAliasTables,
    src: TwinSource<'_>,
    appended: &mut Vec<Stmt>,
) {
    let TwinSource {
        mono_name,
        params,
        body,
        type_params,
        span,
        key,
    } = src;
    let reads_arguments = super::arguments_object_walkers::body_has_any_arguments_touch(ast, body);
    let mut cloner = BodyCloner::new(ast);
    let mut cloned_body = cloner.clone_stmts(body);
    let cloned_params: Vec<Param> = params
        .iter()
        .map(|p| Param {
            name: p.name.clone(),
            type_ann: Some(if p.is_rest { kw::ANY_ARRAY } else { kw::ANY }.to_string()),
            // an `any` slot binds an absent argument as undefined by
            // itself; dropping the optional's implicit default keeps an
            // arguments-reading twin on the argv face, which refuses
            // defaults
            default: p
                .default
                .filter(|&d| !(reads_arguments && super::binds_undefined(cloner.ast, d)))
                .map(|d| cloner.clone_expr(d)),
            is_rest: p.is_rest,
        })
        .collect();
    let reads_receiver = cloner.map.keys().any(|old| {
        matches!(cloner.ast.get_expr(*old), Expr::This | Expr::NewTarget)
            || matches!(cloner.ast.get_expr(*old), Expr::Ident(n) if n == "__this")
    });
    // a body that reads `arguments` mints one too: its argv twin hosts
    // the boxed calls whose count the mono's folded answer misses
    if !reads_receiver
        && !reads_arguments
        && (deferred::defer(&mut cloner, (mono_name, key), type_params, params)
            || !has_lossy_param(cloner.ast, tables, params, type_params))
    {
        neutralize_clone(&mut cloner);
        return;
    }
    super::clone_body_tables::migrate(&mut cloner);
    // The clone happens AFTER Pass 2 / the super rewrite, so the body
    // carries their static forms — sound for the mono (receiver
    // statically this class), unsound under an `any` receiver: the
    // checker's ClassRef arg gate rejects `__cm_<C>__<m>(__this: any)`
    // outright, and spec-wise a method call through a re-bound `this`
    // is a GetV + call (a DynObj receiver's own `m` must shadow the
    // class method). Restore the member-call shape at every
    // this-receiver rewrite site (`cm_this_static_calls` kept the
    // intact Member callee). An instance super site is the super
    // rewrite's — static binding is CORRECT there (§13.3.7.3
    // HomeObject, receiver-independent) but the mono target's ClassRef
    // receiver param rejects `any`, so the twin takes the receiver-aware
    // super kernel instead (`super_site`). A static form with no restore
    // entry at all drops the mint.
    if !restore_dynamic_calls(&mut cloner) {
        neutralize_clone(&mut cloner);
        return;
    }
    nested_params::erase_class_params(&mut cloner, &mut cloned_body);
    let cloned: Vec<crate::ast::ExprId> = cloner.map.values().copied().collect();
    ast.twin_body_exprs.extend(cloned);
    let twin_name = format!("__cmany_{}", &mono_name["__cm_".len()..]);
    ast.cmany_twins
        .insert(mono_name.to_string(), twin_name.clone());
    super::desugar_async_ssa_gate::mark_twin(ast, mono_name, &twin_name);
    appended.push(Stmt::FnDecl {
        name: twin_name,
        type_params: type_params.to_vec(),
        params: cloned_params,
        return_type: Some(kw::any()),
        body: cloned_body,
        is_generator: false,
        span,
    });
}

/// Overwrite every cloned node with the inert `Uninit` leaf — a
/// dropped mint must leave NOTHING a whole-arena walk can match (see
/// the module-doc Ledger note; a stranded cloned ArrowFn was lifted
/// into an orphan `__closure_N` whose construction site never
/// lowers). Side-table entries migrated onto these ids stay behind,
/// keyed by ids nothing references — inert by construction.
pub(super) fn neutralize_clone(cloner: &mut BodyCloner<'_>) {
    let ids: Vec<crate::ast::ExprId> = cloner.map.values().copied().collect();
    for id in ids {
        cloner.ast.exprs[id.0 as usize] = Expr::Uninit;
    }
}

/// Rewrite every cloned static-dispatch call back to its member-call
/// shape (see the call-site comment in [`mint_generic_twin`]). `true`
/// = every static form restored; `false` = a form with no restore
/// entry — the caller neutralizes the clone and drops the mint.
pub(super) fn restore_dynamic_calls(cloner: &mut BodyCloner<'_>) -> bool {
    let new_ids: Vec<crate::ast::ExprId> = cloner.map.values().copied().collect();
    for id in new_ids {
        let Expr::Call { callee, args } = cloner.ast.get_expr(id) else {
            continue;
        };
        let (callee, args) = (*callee, args.clone());
        let Expr::Ident(f) = cloner.ast.get_expr(callee) else {
            continue;
        };
        if !(f.starts_with("__cm_")
            || f.starts_with("__dispatch_")
            || f.starts_with("__supercall__"))
        {
            continue;
        }
        let Some(member) = cloner.ast.cm_this_static_calls.get(&id).copied() else {
            match restore_unrecorded(cloner, id, &args) {
                Some(true) => drop_static_callee(cloner.ast, callee),
                Some(false) => {}
                None => return false,
            }
            continue;
        };
        // Pass 2 prepended the receiver; the intact Member callee's
        // own `obj` (cloned alongside it) carries the receiver read.
        let user_args = args[1..].to_vec();
        cloner.ast.exprs[id.0 as usize] = Expr::Call {
            callee: member,
            args: user_args,
        };
        drop_static_callee(cloner.ast, callee);
    }
    true
}

/// A static form `cm_this_static_calls` holds no member shape for.
/// `Some(true)` = re-spelled (the caller drops the static callee),
/// `Some(false)` = the static call stands, `None` = nothing restores
/// it.
fn restore_unrecorded(
    cloner: &mut BodyCloner<'_>,
    id: crate::ast::ExprId,
    args: &[crate::ast::ExprId],
) -> Option<bool> {
    // Knife 3c (RFC 20260804-fn-this-channel) — a receiver
    // that was not `this` at rewrite time (a typed receiver,
    // or a STATIC body's `this` already minted to the class
    // name) recorded its intact member-call shape as a
    // speculative-demote alt instead. The alt Call was
    // migrated alongside the clone, so restoring is copying
    // its shape over the static-dispatch node (its Member
    // callee's `obj` is the cloned receiver read — for a
    // static-this site, the `__this` the mint just wrote).
    if let Some(alt) = cloner.ast.speculative_cm_rewrites.get(&id).copied() {
        let Expr::Call {
            callee: alt_callee,
            args: alt_args,
        } = cloner.ast.get_expr(alt).clone()
        else {
            return None;
        };
        // Only a receiver the twin rebinds is the twin's to re-spell.
        // Every other one keeps the speculative rewrite, and the
        // checker's demotion (`try_demote_cm_rewrite`) decides it off
        // the receiver's type in the twin, as it does in the mono body:
        // a receiver flowing from a parameter types `any` there and
        // demotes to the any lane, while one the twin does not retype
        // (`const r = new R()`, a module-level instance) keeps its class
        // and the static call, the only lane a typed receiver has.
        // Re-spelling those here left `r.m()` with no lane at all
        // ("unsupported member call shape: m").
        if !receiver_is_rebound(cloner.ast, alt_callee) {
            return Some(false);
        }
        cloner.ast.exprs[id.0 as usize] = Expr::Call {
            callee: alt_callee,
            args: alt_args,
        };
        return Some(true);
    }
    let site = cloner.ast.super_static_sites.get(&id).cloned()?;
    super_site::restore(cloner.ast, id, args, &site).then_some(true)
}

/// Neutralize the static callee a restore just unhooked. Left as a
/// live `Ident(__cm_…)` no call names, it reads as a value escape to
/// every whole-arena census of the method's uses: the vtable-slot argc
/// tier then kept the whole slot off and its rows answered their
/// declared count for `arguments.length`.
fn drop_static_callee(ast: &mut Ast, callee: crate::ast::ExprId) {
    ast.exprs[callee.0 as usize] = Expr::Uninit;
}

/// Is the member call's receiver the one the twin rebinds to its `any`
/// receiver: `__this`, or a static body's `this` that pass 2 already
/// spelled as the class name (knife 2; `rebind_this_sites` turns it
/// into `__this` after this step)?
fn receiver_is_rebound(ast: &Ast, callee: crate::ast::ExprId) -> bool {
    let Expr::Member { obj, .. } = ast.get_expr(callee) else {
        return false;
    };
    matches!(ast.get_expr(*obj), Expr::Ident(name)
        if name == "__this" || ast.class_parents.contains_key(name))
}
