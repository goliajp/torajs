//! RFC 20260805 D1b — the A-normal lift: an `await` that sits INSIDE an
//! expression is hoisted to statement level, where `Stmt::Yield` can
//! take it.
//!
//! `Stmt::Yield` / `YieldInto` are statement-level, so blade 1 moved a
//! function only when every await was the whole of an expression
//! statement or a let init. `console.log("n1", order, await a, order)`
//! kept the synchronous lowering — where `await` is a settled-value
//! read that never suspends, and a thenable is awaited as itself.
//!
//! For one statement the lift rewrites every await at a position it
//! takes into
//!
//! ```text
//! let __aw_<eid>: any = yield <inner>;        (Stmt::YieldInto)
//! ```
//!
//! ahead of the statement and reads the temp in place, preserving
//! evaluation order (§13.3.8.1 ArgumentListEvaluation and its
//! siblings): every operand the statement evaluates BEFORE the await is
//! hoisted into its own `const __awh_<eid>` first — a bare name
//! included, since the binding may be reassigned by whatever runs while
//! this function is suspended (`order` above reads "s" before the
//! suspension and "sa" after). Literals, `this`, a closure literal, a
//! top-level function or class name and a builtin global stay where
//! they are. A call's receiver stays too (`obj.m(x, await p)` re-reads
//! `obj.m` after resumption — a method call must keep its receiver, and
//! hoisting the member would lose it; the receiver binding being
//! reassigned during the suspension is the recorded deviation).
//!
//! A GUARDED position — the right side of `&&` / `||` / `??`, a
//! ternary's branches, what an optional chain evaluates past
//! its nullish test — must not evaluate unconditionally, so it takes
//! the statement form instead of a hoist: `let __awg_<eid>: any` plus
//! an `if` whose branches assign it (`c ? await a : b` → `if (c) { g =
//! await a } else { g = b }`), and the node reads the temp. The caller
//! runs the rewrite over that prefix, so the awaits inside the branches
//! become yields like any statement's.
//!
//! Positions the lift does NOT take, which the caller refuses: an await
//! inside a destructuring target, under a `delete` / `++` / `--` of
//! something that is not a member or index reference, and a nested
//! function body (its awaits are its own). Loop heads and
//! case values are the caller's to place (`desugar_async_sm_rewrite::
//! loops`) — a hoist before the loop is not a re-evaluation per
//! iteration.
//!
//! The rewrite mutates the arena in place, and the caller decides
//! whether to move the function only after the WHOLE body is rewritten;
//! every mutation is therefore logged in a [`LiftLog`] the caller
//! replays backwards when it gives the body up.

use crate::ast::type_ann::{kw, marker};
use std::collections::{HashMap, HashSet};

mod guarded;
mod keys;
mod paren_callee;
mod shape;

use super::desugar_async_sm::{await_inner, expr_has_await};
use super::{Ast, Expr, ExprId, Stmt};
use guarded::guarded_to_statements;
pub(super) use keys::convert_keys_ahead;
pub(super) use shape::can_lift;
use shape::{Shape, shape};

/// Every arena and side-table change the lift made for one body, so a
/// refused move can be undone (`rewrite_body`'s contract).
#[derive(Default)]
pub(super) struct LiftLog {
    exprs: Vec<(ExprId, Expr)>,
    await_reads: Vec<ExprId>,
    yield_values: Vec<ExprId>,
}

impl LiftLog {
    /// Every read of `names` as it is now, ahead of a rename of them in
    /// place, for [`Self::keep_renamed`].
    pub(super) fn reads_of(ast: &Ast, names: &HashMap<String, String>) -> Vec<(ExprId, String)> {
        let reads = ast.exprs.iter().enumerate();
        reads
            .filter_map(|(i, e)| match e {
                Expr::Ident(n) if names.contains_key(n) => Some((ExprId(i as u32), n.clone())),
                _ => None,
            })
            .collect()
    }

    /// Keep the reads of `before` the rename changed, for it to be undone.
    pub(super) fn keep_renamed(&mut self, ast: &Ast, before: Vec<(ExprId, String)>) {
        for (eid, n) in before {
            if !matches!(ast.get_expr(eid), Expr::Ident(m) if *m == n) {
                self.exprs.push((eid, Expr::Ident(n)));
            }
        }
    }

    pub(super) fn undo(self, ast: &mut Ast) {
        for (eid, e) in self.exprs.into_iter().rev() {
            ast.exprs[eid.0 as usize] = e;
        }
        for r in self.await_reads {
            ast.await_value_reads.insert(r);
        }
        for v in self.yield_values {
            ast.await_yield_values.remove(&v);
        }
    }
}

/// Names whose bare read is never hoisted: a top-level function or
/// class (a value read of it must stay a name — the direct-call and
/// class lanes key on it), and the builtin globals.
pub(super) fn stable_names(ast: &Ast) -> HashSet<String> {
    let mut out = HashSet::new();
    for s in crate::ast::toplevel_stmts_flat(ast) {
        if let Stmt::FnDecl { name, .. } | Stmt::ClassDecl { name, .. } = s {
            out.insert(name.clone());
        }
    }
    out
}

/// The lift proper — [`can_lift`] must hold for `eid`. Pushes the
/// hoists and yields onto `prefix` in evaluation order and leaves the
/// rewritten expression at `eid`.
pub(super) fn lift(
    ast: &mut Ast,
    eid: ExprId,
    prefix: &mut Vec<Stmt>,
    stable: &HashSet<String>,
    log: &mut LiftLog,
) {
    if let Some(inner) = await_inner(ast, eid) {
        if expr_has_await(ast, inner) {
            lift(ast, inner, prefix, stable, log);
        }
        let tmp = format!("__aw_{}", eid.0);
        ast.await_value_reads.remove(&eid);
        log.await_reads.push(eid);
        if ast.await_yield_values.insert(inner) {
            log.yield_values.push(inner);
        }
        // the yield carries an `__AwaitMark` so the async generator's
        // driver can tell it from the body's own yields
        // (`desugar_generators_async`)
        let value = super::desugar_generators_async::mint_await_mark(ast, inner);
        prefix.push(Stmt::YieldInto {
            var: tmp.clone(),
            type_ann: Some(kw::any()),
            value,
        });
        replace(ast, eid, Expr::Ident(tmp), log);
        return;
    }
    let kids = match shape(ast, eid) {
        Shape::Leaf | Shape::Refuse(_) => return,
        Shape::Ordered(kids) => {
            if let Expr::ObjectLit { fields } = ast.get_expr(eid) {
                let keys: HashSet<ExprId> = fields
                    .iter()
                    .filter_map(|(_, v)| ast.objlit_computed_keys.get(v).copied())
                    .collect();
                convert_keys_ahead(ast, &kids, |k| keys.contains(&k), log);
            }
            kids
        }
        Shape::Guarded(first, rest) => {
            lift_ordered(ast, &first, prefix, stable, log);
            if !rest.iter().any(|r| expr_has_await(ast, *r)) {
                return;
            }
            if paren_callee::is_paren_callee_call(ast, eid) {
                let args = paren_callee::to_statements(ast, eid, prefix, log);
                lift_ordered(ast, &args, prefix, stable, log);
            } else {
                guarded_to_statements(ast, eid, prefix, log);
            }
            return;
        }
    };
    lift_ordered(ast, &kids, prefix, stable, log);
}

/// The lift of operands evaluated in order: each one up to the last
/// that awaits is lifted, and each one ahead of that last is hoisted.
pub(super) fn lift_ordered(
    ast: &mut Ast,
    kids: &[ExprId],
    prefix: &mut Vec<Stmt>,
    stable: &HashSet<String>,
    log: &mut LiftLog,
) {
    let Some(last) = kids.iter().rposition(|k| expr_has_await(ast, *k)) else {
        return;
    };
    for (i, k) in kids.iter().enumerate() {
        if i > last {
            break;
        }
        if expr_has_await(ast, *k) {
            lift(ast, *k, prefix, stable, log);
        }
        if i < last {
            hoist(ast, *k, prefix, stable, log);
        }
    }
}

/// Bind an operand evaluated ahead of a suspension to a temp, so the
/// resumed expression reads the value the statement had already
/// produced. A spread hoists its operand and keeps the spread.
fn hoist(
    ast: &mut Ast,
    eid: ExprId,
    prefix: &mut Vec<Stmt>,
    stable: &HashSet<String>,
    log: &mut LiftLog,
) {
    match ast.get_expr(eid) {
        Expr::String(_)
        | Expr::Number(_)
        | Expr::BigInt { .. }
        | Expr::Bool(_)
        | Expr::Null
        | Expr::Uninit
        | Expr::Regex { .. }
        | Expr::Closure { .. }
        | Expr::ArrowFn { .. }
        | Expr::This
        | Expr::NewTarget
        | Expr::Elision => {}
        Expr::Ident(n)
            if n.starts_with("__")
                || n == "undefined"
                || n == "arguments"
                || stable.contains(n)
                || super::free_vars_globals::is_global_name(n) => {}
        Expr::Spread { expr } => {
            let inner = *expr;
            hoist(ast, inner, prefix, stable, log);
        }
        // a lift temp read past its nullish test: the temp is not
        // reassigned, and the assertion is not a type a binding takes
        Expr::As { expr, ty_ann }
            if marker::is_nonnull(ty_ann)
                && matches!(ast.get_expr(*expr), Expr::Ident(n) if n.starts_with("__aw")) => {}
        _ => {
            let tmp = format!("__awh_{}", eid.0);
            let moved = ast.get_expr(eid).clone();
            let init = ast.add_expr(moved);
            prefix.push(Stmt::LetDecl {
                mutable: false,
                name: tmp.clone(),
                type_ann: None,
                init,
                is_var: false,
            });
            replace(ast, eid, Expr::Ident(tmp), log);
        }
    }
}

/// Wrap the node at `eid` in `wrap(<the node, moved to a fresh id>)`,
/// the move carrying its await-read mark along.
pub(super) fn wrap(
    ast: &mut Ast,
    eid: ExprId,
    wrap: impl FnOnce(&mut Ast, ExprId) -> Expr,
    log: &mut LiftLog,
) {
    let moved = ast.add_expr(ast.get_expr(eid).clone());
    if ast.await_value_reads.remove(&eid) {
        ast.await_value_reads.insert(moved);
        log.await_reads.push(eid);
    }
    let with = wrap(ast, moved);
    replace(ast, eid, with, log);
}

fn replace(ast: &mut Ast, eid: ExprId, with: Expr, log: &mut LiftLog) {
    let old = std::mem::replace(&mut ast.exprs[eid.0 as usize], with);
    log.exprs.push((eid, old));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slot's undefined read ahead of an await is no binding a
    /// resumed statement could see reassigned: it stays where it is.
    #[test]
    fn an_undefined_slot_ahead_of_an_await_is_not_hoisted() {
        let mut ast = Ast::default();
        let slot = Expr::Ident(format!("{}number", crate::ast::UNDEF_SLOT_MARKER));
        let eid = ast.add_expr(slot.clone());
        let mut prefix = Vec::new();
        let mut log = LiftLog::default();
        hoist(&mut ast, eid, &mut prefix, &HashSet::new(), &mut log);
        assert!(prefix.is_empty());
        assert_eq!(ast.get_expr(eid), &slot);
    }
}
