//! Writes to a name through an assertion on their target.
//!
//! `(k as T) = v` writes `v` into `k`; tsc checks `v` against `T`, so
//! under `as any` a value of any type is TypeScript, and under `as
//! unknown as number` a number is, whatever `k` is. A value that fits
//! `k`'s own type is written as typed. One that does not is held as it
//! is (§13.15.2 converts nothing): the program is checked with it
//! spelled `v as any`, the way `k = v as any` is written, so a binding
//! of a declared type holds an `any` value and an inferred one is typed
//! `any` from its declaration (`let_widen`'s type half).
//!
//! An update `(o.s as any)++` of a `string` or `boolean` property steps
//! it to a number (§13.4.2.1 / §13.4.3.1), which its typed slot cannot
//! hold: the program is checked with the update's receiver spelled `o
//! as any`, as `(o as any).s++` is written, whose [[Set]] parks the
//! number beside the slot. The object keeps its layout. An instance of
//! a class is not respelled: the census keys its store by the class
//! (`check_type_of_post_incr::step_field`).

use std::collections::HashSet;

use super::fixpoint::{begin_rounds, check_to_fixpoint};
use super::{Refused, Round, hidden_any};
use crate::ast::{Ast, Expr, ExprId};

#[cfg(test)]
mod tests;

/// [`hidden_any::settle`] of `ast`, or of `ast` with the written values
/// that do not fit spelled `as any`. A program without such a write is
/// settled as it is; one with them pays one more check, which finds the
/// values that do not fit.
pub(super) fn settle(ast: &Ast) -> Result<Round, Refused> {
    if !asks_a_round(ast) {
        return hidden_any::settle(ast);
    }
    begin_rounds(ast);
    let held_any = check_to_fixpoint(ast).held_any;
    let (unfit, fields) = (held_any.unfit_views, held_any.stepped_fields);
    if unfit.is_empty() && fields.is_empty() {
        return hidden_any::settle(ast);
    }
    hidden_any::settle(&held(ast, &unfit, &fields))
}

/// Whether a write through an assertion can need the extra check: one
/// to a name, or an update of a member (`(o.s as any)++`). An
/// assignment to an asserted member (`(o.x as T) = v`) cannot.
fn asks_a_round(ast: &Ast) -> bool {
    let targets = &ast.asserted_targets;
    let member = |t: &ExprId| matches!(ast.get_expr(*t), Expr::Member { .. });
    let name = |t: &ExprId| matches!(ast.get_expr(*t), Expr::Ident(_) | Expr::UndefSlot(_));
    if targets.keys().any(name) {
        return true;
    }
    targets.keys().any(member)
        && (ast.exprs.iter()).any(|e| {
            matches!(e, Expr::PostIncr { target, .. } if member(target) && targets.contains_key(target))
        })
}

/// `ast` with the value of every assignment in `unfit` and the receiver
/// of every update target in `fields` spelled `as any`.
fn held(ast: &Ast, unfit: &HashSet<ExprId>, fields: &HashSet<ExprId>) -> Ast {
    let mut r = ast.clone();
    for i in 0..r.exprs.len() {
        match r.exprs[i] {
            Expr::Assign { value: v, .. } if unfit.contains(&v) => {
                let w = as_any(&mut r, v);
                if let Expr::Assign { value, .. } = &mut r.exprs[i] {
                    *value = w;
                }
            }
            Expr::Member { obj, .. } if fields.contains(&ExprId(i as u32)) => {
                let w = as_any(&mut r, obj);
                if let Expr::Member { obj, .. } = &mut r.exprs[i] {
                    *obj = w;
                }
            }
            _ => {}
        }
    }
    r
}

/// `v as any`, at `v`'s span.
fn as_any(r: &mut Ast, v: ExprId) -> ExprId {
    let span = r.expr_spans[v.0 as usize];
    let w = r.add_expr(Expr::As {
        expr: v,
        ty_ann: "any".to_string(),
    });
    r.set_expr_span(w, span);
    w
}
