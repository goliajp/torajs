use super::super::{Ast, Expr, ExprId};
use super::is_marker;
use crate::ast::type_ann::marker;

/// The `super.m` read under the assertions of `callee`, when at least
/// one asserts a type (not only `!`).
pub(super) fn asserted_super_read(ast: &Ast, callee: ExprId) -> Option<ExprId> {
    let (mut read, mut asserted) = (callee, false);
    while let Expr::As { expr, ty_ann } = ast.get_expr(read) {
        asserted |= !marker::is_nonnull(ty_ann);
        read = *expr;
    }
    let super_read = matches!(ast.get_expr(read), Expr::Member { obj, .. } if is_marker(ast, *obj));
    (asserted && super_read).then_some(read)
}
