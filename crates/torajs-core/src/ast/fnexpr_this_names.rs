//! Name-census helpers for the [`super::fnexpr_this`] knives — the
//! program-wide BY-NAME walks (declaration counting, shadow
//! detection, `as`-peeling) that knife 2's zero-alias proofs and the
//! named-fn callback mirror share. Split out of
//! [`super::fnexpr_this_recvs`] (rotation 400 file-size split): that
//! sibling answers "which bindings are receivers of shape X", this
//! one answers "how is this NAME declared across the program".
//! Bodies verbatim.
//!
//! 399-04 lives here: the `__cmany_` / `__smany_` twin clones make
//! every by-name census in this file count a method-body declaration
//! twice — `promote_variable_routed`'s decl census compensates
//! (rotation 399), the rest do not yet.

use super::{Expr, Stmt};
use crate::ast::type_ann::kw;

/// Is this the name of a receiver-polymorphic clone?
///
/// Both prefixes are synthesized — no source can spell one — which is
/// the same test the boxed-adapter synthesis and the module-metadata
/// method walk already read them by. Every by-name census that COUNTS
/// declarations must treat a declaration inside one of these bodies
/// as a copy of its mono-body source, not a second declaration
/// (399-04; the walk pattern is `collect_decls_split` in
/// [`super::fnexpr_this_routed`]).
pub(super) fn is_twin_body_name(name: &str) -> bool {
    name.starts_with("__cmany_") || name.starts_with("__smany_") || name.starts_with("__ctorany_")
}

/// Rotation 328 — every binding whose init is a marked fn-expr
/// Closure still carrying `__this` in its capture list. These are the
/// zero-face candidates for the all-direct-call profile: a name never
/// standing in any face position can still promote when its every use
/// is a direct-call callee (the `closure_local` lane seeds a boxed
/// `undefined` into the promoted `__this` slot — §10.2.1.2 strict-mode
/// call-site `this`, the same framing as `this_param.rs` blade 1).
/// Recursion set mirrors [`collect_decls_by_name`]: a decl this walk
/// finds in a position that walk cannot re-find fails its
/// `decls.len() == 1` guard and stays loud — never mis-paired.
///
/// 398-06 — a decl carrying a CONCRETE function-type annotation
/// (`const g: (x: number) => string = function () {…}`) collects
/// too, into the SECOND list: it promotes like the rest, but its
/// name must stay out of `fnexpr_recv_locals` — the static
/// direct-call seed path calls the native entry under the
/// annotation-derived signature, whose param widths split from the
/// body's num_width-narrowed ABI (measured: caller `[F64, I64]` vs
/// callee `(i64, i64)`, `typeof this + x` answering
/// `undefined16384`). Left off the static list, its calls take the
/// runtime `FLAG_CLOSURE_RECV_FIRST` gate
/// (`ssa_lower_call_recv_gate`), whose taken arm re-boxes and
/// dispatches uniform-ABI — no width question. The zero-alias use
/// parity keeps such a binding out of every HOF face, so the
/// `fnexpr_recv_locals` HOF consumers (rotation 260) never need it.
pub(super) fn collect_this_fnexpr_decl_names(
    stmts: &[Stmt],
    exprs: &[Expr],
    fn_expr_exprs: &std::collections::HashSet<super::ExprId>,
    out: &mut Vec<String>,
    annotated_out: &mut Vec<String>,
) {
    for s in stmts {
        if let Stmt::LetDecl {
            name,
            init,
            type_ann,
            ..
        } = s
        {
            let init = peel_as(exprs, *init);
            if fn_expr_exprs.contains(&init)
                && matches!(&exprs[init.0 as usize], Expr::Closure { captures, .. }
                    if captures.iter().any(|c| c == "__this"))
            {
                if type_ann.as_deref().is_none_or(kw::is_any) {
                    out.push(name.clone());
                } else {
                    annotated_out.push(name.clone());
                }
            }
        }
        super::stmt_nested_lists::for_each_nested_list(s, &mut |inner| {
            collect_this_fnexpr_decl_names(inner, exprs, fn_expr_exprs, out, annotated_out)
        });
    }
}

/// Rotation 437 — the HOISTED-VAR spelling of the zero-face profile.
/// `try { var f = function () { …this… }; f(); }` is the dominant
/// test262 spelling of the direct-call shape (the S12.10 with-family
/// wraps everything in `try`), and the decl census above cannot see
/// it: `var_hoist`'s keep-the-fn-type escape hatch is top-level-only
/// (rotation 264), so a nested-block `var f = fn-expr` arrives here
/// split into a fn-scope prelude `let f: any = Uninit` plus an
/// in-place `f = fn-expr` assignment — the LetDecl's init is Uninit
/// and the fn-expr hangs off an `Expr::Assign` instead.
///
/// Collected here: every name whose Assign-target Ident appears
/// EXACTLY ONCE program-wide, where that one assignment's value
/// (as-peeled) is a marked fn-expr Closure still carrying `__this`.
/// One write = the hoisted init; a second write of ANY value is a
/// rebind and the name drops out (its extra target would fail the
/// use-parity anyway — filtering here keeps the two proofs aligned,
/// and keeps the caller's one-target exemption unambiguous). The
/// caller still demands the matching prelude decl (a single LetDecl
/// whose init IS Uninit) before treating the assignment as the init.
pub(super) fn collect_hoisted_fnexpr_assigns(
    exprs: &[Expr],
    fn_expr_exprs: &std::collections::HashSet<super::ExprId>,
) -> std::collections::HashMap<String, (super::ExprId, super::ExprId)> {
    let mut target_counts: std::collections::HashMap<&str, u32> = std::collections::HashMap::new();
    let mut cands: std::collections::HashMap<String, (super::ExprId, super::ExprId)> =
        std::collections::HashMap::new();
    for e in exprs {
        let Expr::Assign { target, value } = e else {
            continue;
        };
        let Expr::Ident(n) = &exprs[target.0 as usize] else {
            continue;
        };
        *target_counts.entry(n.as_str()).or_default() += 1;
        let v = peel_as(exprs, *value);
        if fn_expr_exprs.contains(&v)
            && matches!(&exprs[v.0 as usize], Expr::Closure { captures, .. }
                if captures.iter().any(|c| c == "__this"))
        {
            cands.insert(n.clone(), (*target, v));
        }
    }
    cands.retain(|n, _| target_counts.get(n.as_str()) == Some(&1));
    cands
}

/// Every `Ident(name)` node in the arena, reached or not.
pub(super) fn ident_uses(exprs: &[Expr], name: &str) -> Vec<super::ExprId> {
    exprs
        .iter()
        .enumerate()
        .filter(|(_, e)| matches!(e, Expr::Ident(n) if n == name))
        .map(|(i, _)| super::ExprId(i as u32))
        .collect()
}

/// See past an `as` suffix to the value it ascribes.
///
/// `const K = function () { …this… } as any` and `const K: any =
/// function () { …this… }` declare the same thing, but only the
/// second one used to promote: every test here asks whether the
/// init IS the marked fn-expr, and the suffix spelling hands over an
/// `Expr::As` wrapping it. The use side has the same shape —
/// `(K as any).s()` hides the Ident from the member-object test —
/// and TS asks for that spelling whenever the member is not on the
/// declared type.
pub(super) fn peel_as(exprs: &[Expr], mut e: super::ExprId) -> super::ExprId {
    while let Expr::As { expr, .. } = &exprs[e.0 as usize] {
        e = *expr;
    }
    e
}

/// Every bare Ident that can be the VALUE stored by an expression in
/// a slot position: the `as` suffix peeled, and a conditional's two
/// arms distributed over.
///
/// 591-05. The family's slot shapes each asked `peel_as(…)` then
/// `matches!(Ident)`, which reads `c ? k : k` as "not an Ident" and
/// refuses. But a conditional in a slot position stores WHICHEVER ARM
/// it evaluates into that same slot, so an arm's proof is the slot's
/// proof — the join adds no path the single-Ident spelling did not
/// already have. Nested conditionals recurse for the same reason, and
/// an arm that is not an Ident simply contributes nothing.
///
/// Deliberately used only where the slot's type is spelled exactly
/// `any` (or `any[]`). Nothing here would be unsound elsewhere, but
/// "the annotation says `any`" is what makes each of those proofs
/// unconditional, and a shape whose slot type is inferred rather than
/// spelled should be widened by reading ITS proof, not by inheriting
/// this one.
pub(super) fn slot_value_idents(
    exprs: &[Expr],
    e: super::ExprId,
    out: &mut std::collections::HashSet<super::ExprId>,
) {
    let e = peel_as(exprs, e);
    match &exprs[e.0 as usize] {
        Expr::Ident(_) | Expr::UndefSlot(_) => {
            out.insert(e);
        }
        Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => {
            slot_value_idents(exprs, *then_branch, out);
            slot_value_idents(exprs, *else_branch, out);
        }
        _ => {}
    }
}

/// Every `LetDecl` matching `name`, over the full
/// [`for_each_nested_list`] spine — knife 2's uniqueness guard needs
/// the program-wide count, and it must re-find every decl the
/// candidate walk above can find (same spine = never mis-paired).
pub(super) fn collect_decls_by_name(
    stmts: &[Stmt],
    name: &str,
    out: &mut Vec<(bool, super::ExprId)>,
) {
    for s in stmts {
        if let Stmt::LetDecl {
            mutable,
            name: dn,
            init,
            ..
        } = s
            && dn == name
        {
            out.push((*mutable, *init));
        }
        super::stmt_nested_lists::for_each_nested_list(s, &mut |inner| {
            collect_decls_by_name(inner, name, out)
        });
    }
}

/// Does any NON-LetDecl declaration site rebind `name` — an fn param
/// (incl. lifted closure params), a `catch (name)`, or a for-of /
/// for-in loop variable? Those scopes' `name` reads are different
/// bindings, but the knife-2 use-vs-face parity walks Ident nodes
/// program-wide by NAME, so a shadowed name cannot be paired to its
/// binding syntactically — a mispair would stamp RECV on a face whose
/// runtime value is the shadow. Shadowed names keep the loud reject
/// (same bar as the `decls.len() != 1` guard, which only sees
/// LetDecls).
pub(super) fn name_shadowed_elsewhere(stmts: &[Stmt], name: &str) -> bool {
    shadowed(stmts, name, true)
}

/// Does `name` have more than one binding the scope-paired census can
/// pair: several `LetDecl`s, or one plus a parameter of the name?
pub(super) fn needs_scope_pairing(stmts: &[Stmt], name: &str, decls: usize) -> bool {
    decls != 1 || (name_shadowed_elsewhere(stmts, name) && !name_shadowed_by_non_param(stmts, name))
}

/// [`name_shadowed_elsewhere`] leaving out function parameters, which
/// the scope-paired census pairs as bindings of their own.
pub(super) fn name_shadowed_by_non_param(stmts: &[Stmt], name: &str) -> bool {
    shadowed(stmts, name, false)
}

fn shadowed(stmts: &[Stmt], name: &str, params_count: bool) -> bool {
    for s in stmts {
        let hit = match s {
            Stmt::FnDecl { params, body, .. } => {
                (params_count && params.iter().any(|p| p.name == name))
                    || shadowed(body, name, params_count)
            }
            Stmt::Try {
                body,
                catch_param,
                catch_body,
                finally_body,
                ..
            } => {
                catch_param.as_deref() == Some(name)
                    || shadowed(body, name, params_count)
                    || shadowed(catch_body, name, params_count)
                    || finally_body
                        .as_ref()
                        .is_some_and(|f| shadowed(f, name, params_count))
            }
            Stmt::ForOf { var_name, body, .. } | Stmt::ForOfSplitIter { var_name, body, .. } => {
                var_name == name || shadowed(std::slice::from_ref(body), name, params_count)
            }
            Stmt::For { init, body, .. } => {
                init.as_ref()
                    .is_some_and(|i| shadowed(std::slice::from_ref(i), name, params_count))
                    || shadowed(std::slice::from_ref(body), name, params_count)
            }
            Stmt::While { body, .. } | Stmt::DoWhile { body, .. } | Stmt::Labeled { body, .. } => {
                shadowed(std::slice::from_ref(body), name, params_count)
            }
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                shadowed(std::slice::from_ref(then_branch), name, params_count)
                    || else_branch
                        .as_ref()
                        .is_some_and(|e| shadowed(std::slice::from_ref(e), name, params_count))
            }
            Stmt::Switch { cases, default, .. } => {
                cases.iter().any(|c| shadowed(&c.body, name, params_count))
                    || default
                        .as_ref()
                        .is_some_and(|d| shadowed(d, name, params_count))
            }
            Stmt::Block(inner) | Stmt::Multi(inner) => shadowed(inner, name, params_count),
            _ => false,
        };
        if hit {
            return true;
        }
    }
    false
}
