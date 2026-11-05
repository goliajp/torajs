//! Whether the one `process.argv` of a program is evaluated at most
//! once: a top-level statement evaluates it on the path every run
//! takes through that statement, outside any loop, function, class
//! or branch.

use crate::ast::{Ast, BinOp, Expr, ExprId, Stmt, toplevel_binds, toplevel_stmts_flat};

/// Whether `member`, a `process.argv` of the global `process`, is
/// evaluated by a top-level expression statement or declaration, and
/// there only where every evaluation of that statement reaches it.
pub(super) fn at_top(ast: &Ast, member: ExprId) -> bool {
    if toplevel_binds(ast, "process") {
        return false;
    }
    toplevel_stmts_flat(ast).into_iter().any(|s| {
        let s = match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => inner.as_ref(),
            s => s,
        };
        match s {
            Stmt::Expr(e) | Stmt::LetDecl { init: e, .. } => reaches(ast, *e, member),
            _ => false,
        }
    })
}

/// Whether evaluating `e` always evaluates `target`: the operands an
/// operator or a call evaluates unconditionally, never a short-circuited
/// operand, a branch, or a function body.
fn reaches(ast: &Ast, e: ExprId, target: ExprId) -> bool {
    if e == target {
        return true;
    }
    let to = |x: &ExprId| reaches(ast, *x, target);
    match ast.get_expr(e) {
        Expr::Member { obj, .. } | Expr::OptChain { obj, .. } | Expr::OptIndex { obj, .. } => {
            to(obj)
        }
        Expr::Index { obj, index } => to(obj) || to(index),
        Expr::Call { callee, args } | Expr::NewDynamic { callee, args } => {
            to(callee) || args.iter().any(to)
        }
        Expr::OptCall { callee, .. } => to(callee),
        Expr::New { args, .. } | Expr::Array(args) => args.iter().any(to),
        Expr::BinOp { op, left, right } => {
            to(left) || (!matches!(op, BinOp::LAnd | BinOp::LOr) && to(right))
        }
        Expr::Sequence { left, right } => to(left) || to(right),
        Expr::Nullish { lhs, .. } => to(lhs),
        Expr::Ternary { cond, .. } => to(cond),
        Expr::Unary { expr, .. }
        | Expr::As { expr, .. }
        | Expr::TypeOf { expr }
        | Expr::InstanceOf { expr, .. }
        | Expr::Spread { expr } => to(expr),
        Expr::Assign { target: t, value } => to(t) || to(value),
        _ => false,
    }
}
