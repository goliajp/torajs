//! The one definition of the value-passthrough operators, and the one
//! classification of the value a leaf hands on.

use super::graph::{Graph, Proj, Slot};
use super::scopes::{Resolved, Target};
use crate::ast::{Ast, BinOp, Expr, ExprId};

/// What one leaf of a value is.
pub(super) enum Val {
    /// a closure literal: a cell of the lifted function named
    Closure(String),
    /// a closure cell of no particular function (an element read)
    Cell,
    /// `null` or `undefined`: both slot reprs spell them alike, so they
    /// neither seed a slot nor join one
    Nil,
    /// a function declaration read as a value
    Named(String),
    /// whatever the slot holds
    InSlot(u32),
    /// a function value of unknown shape may come out of it
    Unknown,
    /// no function value comes out of it
    NotFn,
}

/// The expressions whose value `e` hands on unchanged: both arms of a
/// choice, both operands of `??` / `&&` / `||`, the right of a comma,
/// what an `as` wraps, the value an assignment stores.
pub(super) fn leaves(ast: &Ast, e: ExprId, out: &mut Vec<ExprId>) {
    match ast.get_expr(e) {
        Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => {
            leaves(ast, *then_branch, out);
            leaves(ast, *else_branch, out);
        }
        Expr::Nullish { lhs: a, rhs: b }
        | Expr::BinOp {
            op: BinOp::LAnd | BinOp::LOr,
            left: a,
            right: b,
        } => {
            leaves(ast, *a, out);
            leaves(ast, *b, out);
        }
        Expr::Sequence { right, .. } => leaves(ast, *right, out),
        Expr::As { expr, .. } => leaves(ast, *expr, out),
        Expr::Assign { value, .. } => leaves(ast, *value, out),
        _ => out.push(e),
    }
}

pub(super) fn slot_of(g: &mut Graph, t: Option<&Target>) -> Option<u32> {
    match t {
        Some(Target::Slot(s)) => Some(g.slot(s)),
        _ => None,
    }
}

/// The function declaration `e` names, if it is a read of one.
pub(super) fn named_fn<'a>(ast: &Ast, res: &'a Resolved, e: ExprId) -> Option<&'a str> {
    match (ast.get_expr(e), res.targets.get(&e)) {
        (Expr::Ident(_) | Expr::UndefSlot(_), Some(Target::Fn(g))) => Some(g),
        _ => None,
    }
}

/// `g.call` / `g.apply` on a declared `g`, which a later pass rewrites
/// into a direct call of `g`: the declaration and whether it is `call`.
pub(super) fn call_or_apply<'a>(
    ast: &Ast,
    res: &'a Resolved,
    callee: ExprId,
) -> Option<(&'a str, bool)> {
    match ast.get_expr(callee) {
        Expr::Member { obj, name } if name == "call" || name == "apply" => {
            named_fn(ast, res, *obj).map(|g| (g, name == "call"))
        }
        _ => None,
    }
}

pub(super) fn value(ast: &Ast, res: &Resolved, g: &mut Graph, leaf: ExprId) -> Val {
    match ast.get_expr(leaf) {
        Expr::Closure { fn_name, .. } => Val::Closure(fn_name.clone()),
        Expr::Null => Val::Nil,
        Expr::Ident(n) => match res.targets.get(&leaf) {
            Some(Target::Fn(f)) => Val::Named(f.clone()),
            Some(Target::Slot(s)) => Val::InSlot(g.slot(s)),
            Some(Target::Other) => Val::Unknown,
            None if n == "undefined" => Val::Nil,
            None => Val::Unknown,
        },
        Expr::Index { .. } | Expr::OptIndex { .. } => Val::Cell,
        Expr::Member { .. } | Expr::OptChain { .. } => Val::Unknown,
        Expr::Call { callee, .. } | Expr::OptCall { callee, .. } => {
            call_value(ast, res, g, *callee)
        }
        Expr::ArrowFn { .. } | Expr::NewDynamic { .. } | Expr::Super { .. } => Val::Unknown,
        _ => Val::NotFn,
    }
}

/// What a call through `callee` hands back.
fn call_value(ast: &Ast, res: &Resolved, g: &mut Graph, callee: ExprId) -> Val {
    if let Some((f, _)) = call_or_apply(ast, res, callee) {
        let f = f.to_string();
        return Val::InSlot(g.slot(&Slot::Ret { f }));
    }
    match ast.get_expr(callee) {
        Expr::Ident(_) | Expr::UndefSlot(_) | Expr::Call { .. } | Expr::OptCall { .. } => {
            match value(ast, res, g, callee) {
                Val::Named(f) => Val::InSlot(g.slot(&Slot::Ret { f })),
                Val::InSlot(s) => Val::InSlot(g.proj(s, Proj::Ret)),
                _ => Val::Unknown,
            }
        }
        _ => Val::Unknown,
    }
}
