//! Expression-default materialization — RFC 20260729-fn-value-any
//! V2b. Runs right after `desugar_classes` (every function form is a
//! top-level FnDecl by then) and BEFORE `bind_this_param` /
//! `lift_arrow_fns` / the capture passes, so a default moved into
//! the body — an arrow-bearing IIFE included — rides the same
//! pipeline as any other body expression (running later orphaned
//! the moved arrow from the closure lift: `closure capture not in
//! scope`, the gate-caught first cut).
//!
//! ES §9.2 evaluates a parameter default in the CALLEE's scope, in
//! parameter order, whenever the bound argument is undefined. tr's
//! call-site padding cannot express that for an EXPRESSION default:
//! padding `f(x, y = x)`'s call sites with the ExprId of `x` lands
//! the reference in the caller's scope, which either rejects the
//! whole program (`unknown identifier x` — the solo-name shape) or,
//! when the by-NAME method merge bailed on conflicting defaults,
//! silently binds the slot's implicit fill (the t262 dflt-params
//! ref-prior template family — `c.m(9)` answered null where the
//! spec owes 9).
//!
//! The rewrite moves exactly those defaults into the function body:
//!
//! ```text
//! function f(x, y: any = x) { body }
//! →
//! function f(x, y: any = undefined) {
//!   if (y === undefined) y = x;   // callee scope, param order
//!   body
//! }
//! ```
//!
//! The param KEEPS a default (now the `undefined` literal), so the
//! arity/padding machinery is untouched — call sites pad
//! `undefined`, which needs no scope, and the guard fires on it.
//! This is also what makes the runtime bare-call channel correct
//! for free: a detached method invoked through the boxed adapter
//! gets an undefined-filled argv, and the guard materializes the
//! default exactly like a padded site (the S2.38 this-free verdict
//! can stop refusing expression defaults once it learns this — a
//! registered follow-up, not part of this pass).
//!
//! Guarded faces:
//! - On a top-level FnDecl only `any` / unannotated params convert
//!   freely. A typed default converts through the TypedNarrow lane
//!   ONLY when it references a prior param — directly (`h(k: number,
//!   m: number = k + 1)`) or as an arrow's capture, of a later param
//!   too (`h2(k: number, cb: (x) => x = (x) => x + k)`): the
//!   call-site pad pasted the expression into the CALLER's scope —
//!   `unknown identifier k` + runtime ReferenceError where §9.2
//!   wants the callee's params environment (or follows one that
//!   moved, or the body reads its argument values). Any other typed
//!   default keeps the pad / `FnDfltLits` channel (the callee is
//!   static).
//! - On an ArrowFn VALUE (closure / function expression) EVERY
//!   typed default converts through the
//!   TypedNarrow lane: the closure direct call is a CallIndirect
//!   with no static callee, so the pad table cannot fire and a
//!   runtime-undefined `any` argument used to flow through the
//!   any→typed coercion instead of the default (`c(u)` answered NaN
//!   where bun owes 5 — the L3b ① recon shape). The param is renamed
//!   to a `__dflt_<name>` carrier, its slot widened to `any` (so the
//!   entry can SEE the undefined box), and the body head gets the
//!   guard plus `var <name>: <T> = __dflt_<name>` narrowing back to
//!   the declared type — body reads stay typed (the fn-shaped
//!   narrow is the plain any→closure `let` channel).
//! - Literal defaults (`b = 5`) on unannotated params ALSO convert:
//!   §10.2.1.4 fires a default on an explicit `undefined` argument,
//!   which only a callee-side guard can observe (the pad fills
//!   missing positions only). See [`converting_default`].
//! - Guards go right after the directive prologue, ahead of a
//!   destructured param's unpack `let`s (§9.2 order: `__param_destr_N`
//!   takes its default before the unpack reads it).

use super::{Ast, Expr, ExprId, Stmt};

pub(crate) mod body_arguments;
mod conv;
mod ctor_relay;
mod escape;
mod expr_shape;
mod fn_value;
mod guards;
mod later_tdz;
mod nested;
mod nullable;
mod param_scope;
mod thunk;
mod value_entry;

pub(crate) use fn_value::materialize_declared_fn_value;
use guards::build_guards_and_pads;
pub(crate) use guards::guard_widened_defaults;
pub(super) use guards::{build_default_guard, splice_guards};
pub use param_scope::split_param_scope;
pub(crate) use value_entry::{VALUE_ENTRY, value_entry_target};

use conv::{Conv, patch_params};
use escape::Escapes;
pub(crate) use expr_shape::{CalleeReads, LiteralForm, Outer, runs_in_callee};
use expr_shape::{body_safe_default, closure_params, reads_arguments, refs_prior_param};
use nullable::{Aliases, Lane};

/// Shared per-param conversion gate: a body-safe default on an
/// unannotated param or one whose annotation resolves to `any`
/// (`unknown` and a union riding the any lane too, as the slot the
/// twin judge reads). Literal defaults convert too —
/// §10.2.1.4 fires a default on an EXPLICIT `undefined` argument,
/// which the call-site pad can never see (it only fills MISSING
/// positions), so the IsUndefined test must live in the callee as a
/// guard. Two exclusions:
/// - `__yield_arg`: the generator desugar's resume slot keeps its
///   shape-uniform `Number(0)` default across lanes — converting
///   only the any-lane copy desyncs `merge_method_defaults`'
///   `same_literal` check and evicts "next" from the pad table
///   (every `it.next()` then binds the implicit fill: silent
///   wrong, the rotation-275 ref-prior failure shape).
/// - an absent default ([`is_absent_default`]): the `undefined`
///   literal is this pass's own pad value — a guard assigning
///   `undefined` on undefined is a no-op.
fn converting_default(
    ast: &Ast,
    p: &super::Param,
    lane: &Lane,
    prior: &[String],
) -> Option<ExprId> {
    if !lane.any_slot(ast, p) {
        return None;
    }
    guardable_default(ast, p, lane.global_fns(), prior)
}

/// The channel-independent half of the conversion gate: a body-safe
/// default, minus the two exclusions [`converting_default`] documents.
pub(crate) fn guardable_default(
    ast: &Ast,
    p: &super::Param,
    global_fns: &[String],
    prior: &[String],
) -> Option<ExprId> {
    let d = p.default?;
    if p.name == "__yield_arg" {
        return None;
    }
    if is_absent_default(ast, d) {
        return None;
    }
    if !body_safe_default(ast, d, global_fns, prior) {
        return None;
    }
    Some(d)
}

/// The value an omitted argument binds and nothing more: the `undefined`
/// literal (also this pass's own pad), or the per-type sentinel an
/// optional `x?: T` slot is padded with. There is no default to run.
pub(crate) fn is_absent_default(ast: &Ast, d: ExprId) -> bool {
    matches!(ast.get_expr(d), Expr::Ident(n) if n == "undefined")
        || matches!(ast.get_expr(d), Expr::UndefSlot(_))
}

/// TypedNarrow gate (module doc "Guarded faces"): a body-safe
/// default on an annotated param. Answers the declared annotation so
/// the mutate phase can rebuild the typed local — the checked any→T
/// narrow a plain `let y: number[] = someAny` takes, for every T (a
/// value nobody pads cannot leave a default behind). Every ArrowFn
/// takes this lane; a FnDecl takes it only when the default
/// references a prior param (see [`refs_prior_param`]).
fn converting_typed_default(
    ast: &Ast,
    p: &super::Param,
    global_fns: &[String],
    prior: &[String],
) -> Option<(ExprId, String)> {
    let d = guardable_default(ast, p, global_fns, prior)?;
    let ann = p.type_ann.as_deref()?.trim();
    Some((d, ann.to_string()))
}

/// Top-level FnDecl names — pre-bound in the closed-fn-literal check
/// so a reference to one (the t262 harness `Test262Error` shape)
/// doesn't read as a capture. Same construction as `lift_arrow_fns`.
pub(crate) fn top_fn_names(ast: &Ast) -> Vec<String> {
    ast.stmts
        .iter()
        .filter_map(|s| match s {
            Stmt::FnDecl { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

/// See module doc. Walks every top-level FnDecl (all function forms
/// are FnDecls by this point in the pass pipeline — class methods
/// are `__cm_*`, lifted closures `__closure_*`, generator factories
/// their own names) AND every `Expr::ArrowFn` still in the arena:
/// arrow-fn / function-expression VALUES only become FnDecls at
/// `lift_arrow_fns`, which runs AFTER this pass — the t262
/// arrow/function-expression dflt-params families were falling
/// through with their defaults pasted into the caller's scope
/// (`unknown identifier`, rotation 276).
pub fn materialize_expr_defaults(ast: &mut Ast) {
    let global_fns = top_fn_names(ast);
    let aliases = Aliases::default();
    let escapes = Escapes::of(ast);
    value_entry::mint_value_entries(ast, &global_fns, &aliases, &escapes);
    let mut sites = decl_sites(ast, &global_fns, &aliases, &escapes);
    ctor_relay::relay_factory_params(ast, &mut sites);
    let arrow_plans: Vec<_> = (0..ast.exprs.len())
        .map(|ei| {
            (
                ei,
                fn_value::fn_value_conv(ast, ei, &global_fns, &aliases, true),
            )
        })
        .filter(|(_, conv)| !conv.is_empty())
        .collect();
    // Phase B — mutate the FnDecls (guard/pad construction shared
    // with the ArrowFn phase; see `build_guards_and_pads` for the
    // param-order contract).
    let mut by_stmt: std::collections::BTreeMap<usize, Vec<(usize, String, Conv)>> =
        std::collections::BTreeMap::new();
    for (si, pi, name, kind) in sites {
        by_stmt.entry(si).or_default().push((pi, name, kind));
    }
    for (si, mut conv) in by_stmt {
        conv.sort_by_key(|(pi, _, _)| *pi);
        let own_args = conv_reads_arguments(ast, &conv);
        let (at, keep) = match &ast.stmts[si] {
            Stmt::FnDecl {
                name, params, body, ..
            } => (
                ctor_relay::guard_offset(ast, name, body),
                later_tdz::keep_names(params),
            ),
            _ => (0, Vec::new()),
        };
        let (guards, pads) = build_guards_and_pads(ast, conv, &keep);
        let Stmt::FnDecl { params, body, .. } = &mut ast.stmts[si] else {
            unreachable!()
        };
        patch_params(params, pads);
        let mut b = std::mem::take(body);
        if own_args {
            body_arguments::split_body_arguments(ast, &mut b);
        }
        splice_guards(&mut b, guards, at, &ast.exprs);
        if let Stmt::FnDecl { body, .. } = &mut ast.stmts[si] {
            *body = b;
        }
    }
    // Phase B' — same conversion for arrow-fn / fn-expression values
    // still living in the expr arena (nested arrows included: the
    // arena walk sees every ArrowFn regardless of depth).
    for (ei, conv) in arrow_plans {
        fn_value::apply_fn_value_conv(ast, ei, conv);
    }
    // Phase C (424-04) — nested `function` declarations, in the
    // child module (see its doc for why the spine walk exists).
    nested::materialize_nested(ast, &global_fns, &aliases, &escapes);
    thunk::scope_pads_to_top_level(ast, &global_fns);
}

/// Phase A — collect (stmt index, param index, param name,
/// conversion plan) for every converting param, immutably. The
/// FnDecl TypedNarrow lane is gated on a prior-param reference or
/// a body reading argument values — any other typed literal
/// default keeps the pad channel; the ArrowFn lane takes every
/// typed default (no static callee, no pad).
fn decl_sites(
    ast: &Ast,
    global_fns: &[String],
    aliases: &Aliases,
    escapes: &Escapes,
) -> Vec<(usize, usize, String, Conv)> {
    let mut sites: Vec<(usize, usize, String, Conv)> = Vec::new();
    for (si, s) in ast.stmts.iter().enumerate() {
        let Stmt::FnDecl {
            name, params, body, ..
        } = s
        else {
            continue;
        };
        let cx = (global_fns, &[][..], escapes);
        let conv = collect_fn_conv(ast, name, params, body, cx, aliases);
        for (pi, name, kind) in conv {
            sites.push((si, pi, name, kind));
        }
    }
    sites
}

/// Whether a guard of this plan reads the function's own `arguments`.
fn conv_reads_arguments(ast: &Ast, conv: &[(usize, String, Conv)]) -> bool {
    conv.iter().any(|(_, _, k)| match k {
        Conv::Any(d) | Conv::TypedNarrow(d, _) => reads_arguments(ast, *d),
        Conv::Relay => false,
    })
}

/// One fn's conversion plan (module doc "Guarded faces" — the FnDecl
/// gates), shared by the top-level scan and the nested Phase C.
/// `scope`: names an arrow default may capture besides the prior
/// params (see [`fn_value::captured_scope`]).
/// Entries come out in param order. A body that reads its arguments'
/// values takes every typed default too: §10.4.4 shows an argument
/// the caller passed as `undefined` as `undefined`, and only a guard
/// behind an `any` slot keeps that value apart from the default. So
/// does a typed default that reads `arguments`, which names the
/// callee's own object and no binding at the call site.
///
/// An `any` default may also read the names around the function when
/// the callee is the only one that can evaluate it: a method, which a
/// call reaches through a receiver no call site resolves, and a plain
/// function whose value escapes ([`Escapes::fn_value`]). A plain
/// function called only by name keeps such a default at its call
/// sites, where the parameter's type follows the value padded in.
fn collect_fn_conv(
    ast: &Ast,
    fn_name: &str,
    params: &[super::Param],
    body: &[Stmt],
    (global_fns, scope, escapes): (&[String], &[String], &Escapes),
    aliases: &Aliases,
) -> Vec<(usize, String, Conv)> {
    let reads_values =
        super::arguments_object_walkers::body_has_non_length_arguments_touch(ast, body);
    let lane = Lane::new(body, global_fns, reads_values, aliases);
    let callee_only = std::cell::OnceCell::new();
    let callee_only = || *callee_only.get_or_init(|| escapes.callee_only(ast, fn_name, body));
    // a flagged derived constructor declares its this-binding flag
    // ahead of where the guards go, so a default may read it like a
    // prior param
    let flag = super::desugar_classes_this_tdz::FLAG;
    let flagged = ctor_relay::ctor_class(fn_name).is_some()
        && body
            .iter()
            .any(|s| matches!(s, Stmt::LetDecl { name, .. } if name == flag));
    let mut conv: Vec<(usize, String, Conv)> = Vec::new();
    // a pad runs before every guard, so a typed default after one
    // that moved has to move too (§10.2.11 order)
    let mut moved = false;
    for (pi, p) in params.iter().enumerate() {
        let mut prior = closure_params(params, pi, true);
        if flagged {
            prior.push(flag.to_string());
        }
        prior.extend(scope.iter().cloned());
        let own_len = prior.len();
        if let Some(d) = p.default
            && !is_absent_default(ast, d)
            && lane.any_slot(ast, p)
            && callee_only()
        {
            prior.extend(lane.outer_reads(ast, d));
        }
        let any = converting_default(ast, p, &lane, &prior);
        prior.truncate(own_len);
        if let Some(d) = any {
            conv.push((pi, p.name.clone(), Conv::Any(d)));
            moved = true;
        } else if let Some(d) = lane.moved_default(ast, (params, pi), &prior) {
            conv.push((pi, p.name.clone(), Conv::Any(d)));
            moved = true;
        } else if let Some((d, ann)) = converting_typed_default(ast, p, global_fns, &prior)
            && (moved
                || reads_values
                || reads_arguments(ast, d)
                || refs_prior_param(ast, params, pi, d, global_fns))
        {
            conv.push((pi, p.name.clone(), Conv::TypedNarrow(d, ann)));
            moved = true;
        }
    }
    conv
}
