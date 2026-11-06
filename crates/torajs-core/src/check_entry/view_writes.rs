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
    let mut targets = ast.asserted_targets.keys();
    if !targets.any(|t| matches!(ast.get_expr(*t), Expr::Ident(_))) {
        return hidden_any::settle(ast);
    }
    begin_rounds(ast);
    let unfit = check_to_fixpoint(ast).held_any.unfit_views;
    if unfit.is_empty() {
        return hidden_any::settle(ast);
    }
    hidden_any::settle(&held(ast, &unfit))
}

/// `ast` with the value of every assignment in `unfit` spelled `as any`.
fn held(ast: &Ast, unfit: &HashSet<ExprId>) -> Ast {
    let mut r = ast.clone();
    for i in 0..r.exprs.len() {
        let Expr::Assign { value: v, .. } = r.exprs[i] else {
            continue;
        };
        if !unfit.contains(&v) {
            continue;
        }
        let span = r.expr_spans[v.0 as usize];
        let w = r.add_expr(Expr::As {
            expr: v,
            ty_ann: "any".to_string(),
        });
        r.set_expr_span(w, span);
        if let Expr::Assign { value, .. } = &mut r.exprs[i] {
            *value = w;
        }
    }
    r
}
