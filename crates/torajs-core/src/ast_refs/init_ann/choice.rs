//! The canonical spelling of an initializer that picks one of several
//! function cells (`c ? a : b`, `(x, a)`, `[a][0]`, `({ k: a }).k`):
//! every cell it can answer, under one spelling. The value is one of
//! those cells, so the slot it lands in takes the slot each of them
//! would, and both the checker and the lowerer read this one string.

use super::{alias_canon, lifted_closure_fn_canon};
use crate::ast::{Ast, Expr, ExprId};

/// The one spelling every function cell `init` can answer shares, when
/// `init` is a choice ([`choice_canon`]); `None` when it is not one, a
/// leaf is not a function cell, or two leaves spell differently (a
/// union of two signatures no typed call can serve).
pub fn cell_choice_fn_canon(ast: &Ast, init: ExprId) -> Option<String> {
    choice_canon(ast, init, &[])
}

/// Whether `init` is a choice whose every leaf is a function cell
/// while no one spelling covers them all: the value is a union of
/// function types, which only the `any` slot can hold.
pub fn choice_of_unlike_cells(ast: &Ast, init: ExprId) -> bool {
    is_choice(ast, init) && cell_choice_fn_canon(ast, init).is_none() && all_cells(ast, init, &[])
}

/// A choice root: a conditional, a comma, an element read off an array
/// literal, or a property read off an object literal. An assertion is
/// not one (it spells the type it asserts), and neither are the
/// short-circuit operators (an operand that is not a function can be
/// the answer).
fn is_choice(ast: &Ast, e: ExprId) -> bool {
    match ast.get_expr(e) {
        Expr::Ternary { .. } | Expr::Sequence { .. } => true,
        Expr::Index { obj, .. } => matches!(ast.get_expr(*obj), Expr::Array(_)),
        Expr::Member { obj, .. } => matches!(ast.get_expr(*obj), Expr::ObjectLit { .. }),
        _ => false,
    }
}

/// The values a choice can answer, one level down; `None` when the
/// object literal's field cannot be read off the literal by name (no
/// such field, or a computed / accessor / spread member that could
/// answer it instead).
fn arms(ast: &Ast, e: ExprId) -> Option<Vec<ExprId>> {
    Some(match ast.get_expr(e) {
        Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => vec![*then_branch, *else_branch],
        Expr::Sequence { right, .. } => vec![*right],
        Expr::Index { obj, .. } => match ast.get_expr(*obj) {
            Expr::Array(els) if !els.is_empty() => els.clone(),
            _ => return None,
        },
        Expr::Member { obj, name } => {
            let Expr::ObjectLit { fields } = ast.get_expr(*obj) else {
                return None;
            };
            let names: Option<Vec<&str>> = fields.iter().map(|(k, _)| k.as_str()).collect();
            if names?.iter().any(|n| n.starts_with("__")) {
                return None;
            }
            let (_, v) = fields
                .iter()
                .rev()
                .find(|(k, _)| k.as_str() == Some(name))?;
            vec![*v]
        }
        _ => return None,
    })
}

pub(super) fn choice_canon<'a>(ast: &'a Ast, e: ExprId, seen: &[&'a str]) -> Option<String> {
    if !is_choice(ast, e) {
        return None;
    }
    let mut out: Option<String> = None;
    for arm in arms(ast, e)? {
        let c = unit_canon(ast, arm, &mut seen.to_vec())?;
        if out.as_ref().is_some_and(|o| *o != c) {
            return None;
        }
        out = Some(c);
    }
    out
}

/// The spelling of one function cell: a lifted closure, a binding that
/// holds one, or a nested choice. A method closure stays out: read off
/// its literal and called bare, it has no receiver to hand on.
fn unit_canon<'a>(ast: &'a Ast, e: ExprId, seen: &mut Vec<&'a str>) -> Option<String> {
    match ast.get_expr(e) {
        Expr::Closure { fn_name, .. } if !ast.fnexpr_recv_fns.contains(fn_name) => {
            lifted_closure_fn_canon(ast, fn_name)
        }
        Expr::Closure { .. } => None,
        Expr::Ident(_) | Expr::UndefSlot(_) => alias_canon(ast, e, seen),
        _ => choice_canon(ast, e, seen),
    }
}

/// Whether every leaf of the choice `e` is a function cell, spelled or
/// not.
fn all_cells<'a>(ast: &'a Ast, e: ExprId, seen: &[&'a str]) -> bool {
    let Some(arms) = arms(ast, e) else {
        return false;
    };
    arms.into_iter().all(|a| match ast.get_expr(a) {
        Expr::Closure { fn_name, .. } => !ast.fnexpr_recv_fns.contains(fn_name),
        Expr::Ident(_) | Expr::UndefSlot(_) => alias_canon(ast, a, &mut seen.to_vec()).is_some(),
        _ => is_choice(ast, a) && all_cells(ast, a, seen),
    })
}

#[cfg(test)]
mod tests;
