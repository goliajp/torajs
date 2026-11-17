//! The expressions a value may be handed on through unchanged: either
//! arm of a choice (`?:`, `??`, `||`, `&&`), the right of a comma, the
//! operand of an `as`. The census asks each arm of what a slot is
//! handed (`fn_face_slot::census_value`), and the monomorph pass asks
//! the same arms of what a callee hands on (`any_ret::hands_on`).

use crate::ast::{Ast, BinOp, Expr, ExprId};

/// The arms `e` may hand on, the second absent for one that has a
/// single one; `None` when `e` is not such an expression.
pub(crate) fn arms(ast: &Ast, e: ExprId) -> Option<(ExprId, Option<ExprId>)> {
    match ast.get_expr(e) {
        &Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => Some((then_branch, Some(else_branch))),
        &Expr::Nullish { lhs: a, rhs: b }
        | &Expr::BinOp {
            op: BinOp::LAnd | BinOp::LOr,
            left: a,
            right: b,
        } => Some((a, Some(b))),
        &Expr::Sequence { right, .. } => Some((right, None)),
        &Expr::As { expr, .. } => Some((expr, None)),
        _ => None,
    }
}
