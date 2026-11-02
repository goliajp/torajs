//! The rewrites that route a site of a typed `var` through its flag.

use super::super::super::{Ast, BinOp, Expr, ExprId};

/// The update `x++` becomes `flag ? x++ : (x = NaN, flag = true, x)`:
/// before any write the binding is undefined, whose update is NaN
/// (§13.4.2.1 ToNumeric) whatever the slot holds.
pub(super) fn incr_through(ast: &mut Ast, node: ExprId, flag: &str, name: &str) {
    let cond = ast.add_expr(Expr::Ident(flag.to_string()));
    let incr = ast.exprs[node.0 as usize].clone();
    let then_branch = ast.add_expr(incr);
    let target = ast.add_expr(Expr::Ident(name.to_string()));
    let value = ast.add_expr(Expr::Ident("NaN".to_string()));
    let left = ast.add_expr(Expr::Assign { target, value });
    let set = set_flag(ast, flag);
    let read = ast.add_expr(Expr::Ident(name.to_string()));
    let right = ast.add_expr(Expr::Sequence {
        left: set,
        right: read,
    });
    let else_branch = ast.add_expr(Expr::Sequence { left, right });
    ast.exprs[node.0 as usize] = Expr::Ternary {
        cond,
        then_branch,
        else_branch,
    };
}

/// The update `x++` of an F64 slot that may hold the undefined
/// sentinel becomes `x === undefined ? (x = NaN) : x++`: stepping the
/// sentinel's bits would keep them where the step folds, and the
/// binding would still read undefined.
pub(in crate::ast) fn incr_from_sentinel(ast: &mut Ast, node: ExprId, name: &str) {
    let left = ast.add_expr(Expr::Ident(name.to_string()));
    let right = ast.add_expr(Expr::Ident("undefined".to_string()));
    let cond = ast.add_expr(Expr::BinOp {
        op: BinOp::Eq,
        left,
        right,
    });
    let target = ast.add_expr(Expr::Ident(name.to_string()));
    let value = ast.add_expr(Expr::Ident("NaN".to_string()));
    let then_branch = ast.add_expr(Expr::Assign { target, value });
    let incr = ast.exprs[node.0 as usize].clone();
    let else_branch = ast.add_expr(incr);
    ast.exprs[node.0 as usize] = Expr::Ternary {
        cond,
        then_branch,
        else_branch,
    };
}

/// `flag = true`
pub(in crate::ast) fn set_flag(ast: &mut Ast, flag: &str) -> ExprId {
    let target = ast.add_expr(Expr::Ident(flag.to_string()));
    let value = ast.add_expr(Expr::Bool(true));
    ast.add_expr(Expr::Assign { target, value })
}

/// The read becomes `flag ? x : <undefined>`.
pub(in crate::ast) fn read_through(
    ast: &mut Ast,
    eid: ExprId,
    flag: &str,
    name: &str,
    undefined: &str,
) {
    let cond = ast.add_expr(Expr::Ident(flag.to_string()));
    let then_branch = ast.add_expr(Expr::Ident(name.to_string()));
    let else_branch = ast.add_expr(Expr::Ident(undefined.to_string()));
    ast.exprs[eid.0 as usize] = Expr::Ternary {
        cond,
        then_branch,
        else_branch,
    };
}

/// The write `x = v` becomes `(x = v, (flag = true, x))`: once it has
/// stored, the binding holds a value.
pub(in crate::ast) fn set_on_write(ast: &mut Ast, assign: ExprId, flag: &str, name: &str) {
    let write = ast.exprs[assign.0 as usize].clone();
    let left = ast.add_expr(write);
    let set = set_flag(ast, flag);
    let value = ast.add_expr(Expr::Ident(name.to_string()));
    let right = ast.add_expr(Expr::Sequence {
        left: set,
        right: value,
    });
    ast.exprs[assign.0 as usize] = Expr::Sequence { left, right };
}
