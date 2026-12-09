//! Dynamic-spread callee wrap (RFC 20260815-fn-value-rest-spread,
//! knife 3 second half — the sp5 residue).
//!
//! A spread-carrying call whose bare-Ident callee names a top-level
//! FnDecl normally never reaches the runtime spread lane: the static
//! expanders own the direct-call shapes (`apply_rest_args` packs any
//! rest-callee site with enough required args; `apply_spread_args`
//! index-expands the single-trailing-spread fixed-arity shape). The
//! shapes they decline — a NON-trailing spread (`four(1, ...mid,
//! 4)`), multiple spreads, a non-Ident spread source against a
//! fixed-arity callee, a rest callee starved of its required prefix —
//! used to die loud at `box_to_any(FnSig)` in the runtime lane's
//! callee boxing (the rotation 372 recorded boundary).
//!
//! This pass rewrites exactly those declined callees to their
//! canonical closure value (`Closure { __forward_<name>, [] }`, the
//! fn-to-closure forwarder machinery), so the runtime spread kernel
//! receives a boxable callee and dispatches through the boxed dual
//! entry, which feeds the true runtime argc (a rest callee re-packs
//! its tail there — the knife-2 adapter).
//!
//! Ordering is load-bearing three ways:
//! - AFTER `desugar_arguments_object`: a callee that reads argument
//!   VALUES wraps only when that pass admitted it to the argv face
//!   (its relay's adapter then carries the values; an unadmitted one
//!   would lose them in the relay — the ba9095b4 lesson); the
//!   side-tables consulted here are filled by that pass.
//!   A LENGTH-only head-less callee does wrap since rotation 416: the
//!   relay carries its own runtime argc into the callee's hidden slot
//!   (RFC 20260815 blade 5), so the count survives the hop, and the
//!   static expanders decline those sites on purpose — leaving them
//!   unwrapped meant both passes stood aside and the bare fn name
//!   died loud in the runtime lane's callee boxing.
//! - AFTER `apply_default_args`: a defaulted-param callee must NOT
//!   wrap either (defaults are call-site-substituted by the static
//!   expanders; the dynamic lane has no default story), and the skip
//!   below keeps such shapes on the checker's loud reject.
//! - BEFORE `apply_rest_args` / `apply_spread_args`: the wrap gate
//!   mirrors their accept conditions, standing aside wherever a
//!   static expander will take the site (wrapping those hijacked the
//!   known-arity direct calls into the dynamic lane — the rotation
//!   372 six-red). A wrapped callee is a Closure literal, which both
//!   expanders skip, so no site is processed twice.
//!
//! Synthetic callees (`__new_*` factories, `__cm_*` super chains —
//! any `__` prefix) stay out entirely: the static expanders are the
//! semantic owners of their shapes, and an arity-0 derived-class
//! factory wrapped here would flip its loud reject into
//! silently-uninitialized fields.

use super::apply_args::peel_hidden_params;
use super::apply_spread_evidence::{ArrayEvidence, collect_array_evident};
use super::forwarders_object::{snapshot_fn_sigs, synthesize_forwarder_decls};
use super::{Ast, Expr, ExprId};
use std::collections::HashSet;

pub fn wrap_dynamic_spread_callees(ast: &mut Ast) {
    let (fn_sigs, existing_forwarders, _fn_type_params) = snapshot_fn_sigs(ast);
    if fn_sigs.is_empty() {
        return;
    }
    let evident = collect_array_evident(ast);
    // A module that installs a `Symbol.iterator` stands the static
    // expanders down wholesale (`apply_spread_args`), so the question
    // below — "will one of them take this site?" — is already
    // answered no, whatever the shape says. Missing that leaves a bare
    // fn name on the runtime spread lane, which cannot box it.
    let static_expanders_stood_down =
        crate::builtin_proto_shadow::collect_shadowed_builtin_methods(ast).iterator_hook_written();
    let mut targets: HashSet<String> = HashSet::new();
    let mut rewrites: Vec<(ExprId, String)> = Vec::new();
    let relay_sites = super::arguments_object_static_argv::forwarder_call_callee_eids(ast);
    for i in 0..ast.exprs.len() {
        let Expr::Call { callee, args } = &ast.exprs[i] else {
            continue;
        };
        let callee = *callee;
        // A relay's own forwarding call (`__forward_<t>` returning
        // `t(...xs)`) is the static route by construction. Wrapping
        // it hands the relay a closure over ITSELF: `(gr as any)(1)`
        // on a rest fn that reads `arguments.length` then recursed
        // at compile time until the stack ran out — the target sat
        // in `headless_argc_fns` (so the static-expander stand-aside
        // below did not fire) and in no touch set (the value read
        // was excluded, not registered).
        if relay_sites.contains(&callee.0) {
            continue;
        }
        // Synthetic callees stay out (module doc) — except a static
        // method's `__sm_` body on the head-less tier: it has no
        // receiver and no factory semantics, its relay is the plain-fn
        // relay, and the adapter enters it with the true list (argv
        // face) or carries the true count into its hidden slot
        // (length-only body), exactly as for a top-level fn (rotation
        // 626: `C.m(42, ...arr)` on `static m(a) { … arguments … }`
        // died at the callee boxing; its zero-param twin rode the
        // direct feed all along).
        let name = match ast.get_expr(callee) {
            Expr::Ident(n)
                if !n.starts_with("__")
                    || (n.starts_with("__sm_") && ast.headless_argc_fns.contains(n)) =>
            {
                n.clone()
            }
            _ => continue,
        };
        if !args
            .iter()
            .any(|a| matches!(ast.get_expr(*a), Expr::Spread { .. }))
        {
            continue;
        }
        let Some((params, _, _)) = fn_sigs.get(&name) else {
            continue;
        };
        let user = peel_hidden_params(params);
        // A head-less callee the argv face ADMITTED does wrap: its
        // relay's boxed adapter enters it with the true argc and argv
        // (`ssa_lower_boxed_entry::relay`), so the runtime spread
        // lane feeds the whole list — `g(1, ...xs)` on `function
        // g(a) { arguments[2] }` was a loud `box_to_any(FnSig)`
        // before (test262 top cluster ②). Its zero-declared shape
        // stays bare: `try_lower_headless_argv_spread` feeds that one
        // straight off the list, no relay hop.
        let argv_admitted = ast.headless_argv_fns.contains(&name);
        if argv_admitted && user.is_empty() {
            continue;
        }
        // Argument VALUES a face did NOT admit have no channel
        // through the relay, so those callees keep the loud reject.
        // The head-less argc tier does not: the `__forward_` relay
        // carries its OWN runtime argc into a head-less callee's
        // hidden slot (RFC 20260815 blade 5), so a spread site's true
        // count reaches the body — the relay is fed by the boxed
        // adapter, which knows it. A rest-tailed callee on that tier
        // reads its values off its own parameters, which the adapter
        // fills, rest included — the relay is its route for a spread
        // that starves the fixed parameters, which `apply_rest_args`
        // cannot pack.
        let rest_relay = user.last().is_some_and(|p| p.is_rest)
            && ast.headless_argc_fns.contains(&name)
            && !static_expander_takes(ast, args, user, &evident);
        if !argv_admitted
            && !rest_relay
            && (ast.closure_argv_fns.contains(&name)
                || ast.headless_argv_touch_fns.contains(&name)
                || ast.closure_argc_locals.contains(&name)
                || ast.closure_argv_locals.contains(&name))
        {
            continue;
        }
        // A default the CALL SITE still has to substitute is one the
        // dynamic lane cannot replay, and such a shape keeps the loud
        // reject. One that already moved INTO the body does not:
        // `materialize_expr_defaults` leaves the `undefined` literal
        // behind it, and the guard it spliced fires on whatever the
        // relay pads — which is exactly undefined. Reading the whole
        // skip off "has a default" put every converted callee on the
        // loud reject too, for a substitution nobody was waiting for.
        if needs_call_site_default(ast, user) {
            continue;
        }
        // …but only when it really will. `apply_spread_args` skips an
        // arguments-carrying callee on purpose (its index-read
        // expansion trims the list to the declared arity and the real
        // argc dies with the trimmed tail), so for those sites the
        // shape test below answers yes about a pass that is about to
        // decline. Left to itself that gap put a bare fn name on the
        // runtime spread lane, which cannot box it — a loud
        // "box_to_any element type FnSig" where the two passes each
        // assumed the other had it.
        if !static_expanders_stood_down
            && !ast.headless_argc_fns.contains(&name)
            && static_expander_takes(ast, args, user, &evident)
        {
            continue;
        }
        targets.insert(name.clone());
        rewrites.push((callee, name));
    }
    if rewrites.is_empty() {
        return;
    }
    let (new_decls, renames) =
        synthesize_forwarder_decls(ast, &targets, &fn_sigs, &existing_forwarders);
    for (eid, target) in rewrites {
        if let Some(forward_name) = renames.get(&target) {
            ast.exprs[eid.0 as usize] = Expr::Closure {
                fn_name: forward_name.clone(),
                captures: Vec::new(),
            };
        }
    }
    ast.stmts.extend(new_decls);
}

/// Whether some parameter still expects the CALL SITE to write its
/// default in. A default that `materialize_expr_defaults` already
/// moved into the body leaves the `undefined` literal in its place,
/// and the guard spliced there fires on exactly what the relay pads —
/// so the dynamic lane replays it for free. A self-contained literal
/// default (`a = 5`, `b = "x"`) is replayed by the boxed adapter
/// itself (S2.39 `dflt_lits`, the same table the relay redirect
/// hands the target), so it does not need the site either. Neither does
/// the per-type undefined an optional `x?: T` is padded with: the
/// adapter answers the relay's undefined pad with the slot's own
/// undefined. Only an expression default — one that may read a prior
/// parameter — does.
fn needs_call_site_default(ast: &Ast, user: &[super::Param]) -> bool {
    user.iter().any(|p| {
        p.default.is_some_and(|d| {
            !super::apply_args_materialize::is_absent_default(ast, d)
                && crate::ssa_lower_boxed_entry::DfltLit::of_default(ast, d).is_none()
        })
    })
}

/// Mirror of the static expanders' accept conditions — `true` means
/// a later pass will consume this site, so the wrap stands aside.
/// `evident` is `apply_spread_evidence::collect_array_evident`: the
/// fixed-arity expander index-reads its source, so it takes an Ident
/// only when that Ident is syntactically an array (rotation 626); a
/// generator / Set / string Ident is this pass's to wrap, and the
/// runtime lane iterates it.
pub(super) fn static_expander_takes(
    ast: &Ast,
    args: &[ExprId],
    user: &[super::Param],
    evident: &ArrayEvidence,
) -> bool {
    if user.last().is_some_and(|p| p.is_rest) {
        // `apply_rest_args` packs a site whose required prefix is
        // covered (its trailing args bundle into the rest array,
        // spreads included via the array-literal / Array.from arms).
        // Covered by the args that are STILL ARGUMENTS: a spread
        // stands for an unknown number of them, so it settles no
        // position — `g(...xs)` on `g(x, ...r)` binds `x` to `xs[0]`
        // and the rest to the tail, which no static packing can
        // spell. Counting the spread itself toward the prefix made
        // this pass stand aside for an expander that then also
        // declined, and the bare fn name reached the runtime lane it
        // cannot be boxed for — a loud `unknown ident` on ordinary
        // JavaScript, the exact "rest callee starved of its required
        // prefix" shape the module doc names as this pass's own.
        let settled = args
            .iter()
            .take_while(|a| !matches!(ast.get_expr(**a), Expr::Spread { .. }))
            .count();
        return settled >= user.len() - 1;
    }
    // `apply_spread_args` takes exactly one spread, at the last
    // position, over an evident-array Ident source, with the fixed
    // prefix inside the declared arity.
    let spread_count = args
        .iter()
        .filter(|a| matches!(ast.get_expr(**a), Expr::Spread { .. }))
        .count();
    if spread_count != 1 {
        return false;
    }
    let Some((&last, prefix)) = args.split_last() else {
        return false;
    };
    let Expr::Spread { expr } = ast.get_expr(last) else {
        return false;
    };
    matches!(ast.get_expr(*expr), Expr::Ident(n) if evident.contains(ast, n))
        && prefix.len() <= user.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::Param;

    fn param(name: &str, is_rest: bool) -> Param {
        Param {
            name: name.into(),
            type_ann: None,
            default: None,
            is_rest,
        }
    }

    fn defaulted(name: &str, default: Option<ExprId>) -> Param {
        Param {
            name: name.into(),
            type_ann: None,
            default,
            is_rest: false,
        }
    }

    #[test]
    fn a_row_with_no_defaults_wants_nothing_from_the_call_site() {
        let ast = Ast::default();
        assert!(!needs_call_site_default(&ast, &[defaulted("x", None)]));
    }

    #[test]
    fn an_expression_default_wants_the_call_site() {
        let mut ast = Ast::default();
        let prior = ast.add_expr(Expr::Ident("y".into()));
        assert!(needs_call_site_default(
            &ast,
            &[defaulted("x", Some(prior))]
        ));
    }

    /// The adapter replays a literal itself (S2.39), so the site is
    /// not needed for it.
    #[test]
    fn a_literal_default_is_the_adapters_to_replay() {
        let mut ast = Ast::default();
        let five = ast.add_expr(Expr::Number(5.0));
        assert!(!needs_call_site_default(
            &ast,
            &[defaulted("x", Some(five))]
        ));
    }

    #[test]
    fn a_default_already_moved_into_the_body_does_not() {
        // the pad `materialize_expr_defaults` leaves in its place
        let mut ast = Ast::default();
        let undef = ast.add_expr(Expr::Ident("undefined".into()));
        assert!(!needs_call_site_default(
            &ast,
            &[defaulted("x", Some(undef))]
        ));
    }

    /// `x?: string[]` pads with the slot's own undefined, which the
    /// adapter answers the relay's pad with
    #[test]
    fn an_optional_slot_pad_does_not() {
        let mut ast = Ast::default();
        let pad = ast.add_expr(Expr::UndefSlot("string[]".into()));
        assert!(!needs_call_site_default(&ast, &[defaulted("x", Some(pad))]));
    }

    #[test]
    fn one_unconverted_default_speaks_for_the_whole_row() {
        let mut ast = Ast::default();
        let undef = ast.add_expr(Expr::Ident("undefined".into()));
        let prior = ast.add_expr(Expr::Ident("x".into()));
        assert!(needs_call_site_default(
            &ast,
            &[defaulted("x", Some(undef)), defaulted("y", Some(prior))]
        ));
    }

    /// `(ast, args)` for one call's argument list, `true` marking a
    /// spread.
    fn call_args(spreads: &[bool]) -> (Ast, Vec<ExprId>) {
        let mut ast = Ast::default();
        let args = spreads
            .iter()
            .map(|&sp| {
                let inner = ast.add_expr(Expr::Ident("xs".into()));
                if sp {
                    ast.add_expr(Expr::Spread { expr: inner })
                } else {
                    inner
                }
            })
            .collect();
        (ast, args)
    }

    /// The shape this pass exists for: a rest callee whose required
    /// prefix the spread cannot settle.
    #[test]
    fn a_leading_spread_settles_no_required_parameter() {
        let (ast, args) = call_args(&[true]);
        let user = [param("x", false), param("r", true)];
        assert!(!static_expander_takes(
            &ast,
            &args,
            &user,
            &ArrayEvidence::of_declared(&[])
        ));
    }

    /// Once the prefix IS settled by real arguments, the static
    /// expander owns the site and this pass stands aside.
    #[test]
    fn a_settled_prefix_leaves_the_site_to_the_static_expander() {
        let (ast, args) = call_args(&[false, true]);
        let user = [param("x", false), param("r", true)];
        assert!(static_expander_takes(
            &ast,
            &args,
            &user,
            &ArrayEvidence::of_declared(&[])
        ));
    }

    /// A callee that is nothing but a tail has no prefix to settle.
    #[test]
    fn a_tail_only_callee_needs_nothing_settled() {
        let (ast, args) = call_args(&[true]);
        let user = [param("r", true)];
        assert!(static_expander_takes(
            &ast,
            &args,
            &user,
            &ArrayEvidence::of_declared(&[])
        ));
    }

    /// Two required parameters, one spread: still unsettled.
    #[test]
    fn one_settled_argument_is_not_two() {
        let (ast, args) = call_args(&[false, true]);
        let user = [param("x", false), param("y", false), param("r", true)];
        assert!(!static_expander_takes(
            &ast,
            &args,
            &user,
            &ArrayEvidence::of_declared(&[])
        ));
    }

    /// The fixed-arity expander index-reads its source, so it takes
    /// an Ident only when that Ident is syntactically an array.
    #[test]
    fn a_fixed_arity_site_is_taken_only_over_an_evident_array() {
        let (ast, args) = call_args(&[false, true]);
        let user = [param("x", false), param("y", false)];
        let evident = ArrayEvidence::of_declared(&["xs"]);
        assert!(static_expander_takes(&ast, &args, &user, &evident));
        assert!(!static_expander_takes(
            &ast,
            &args,
            &user,
            &ArrayEvidence::of_declared(&[])
        ));
    }
}
