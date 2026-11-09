//! The array method calls that store their arguments into an array.

use crate::ast::{Ast, Expr, ExprId};

/// The arguments the array method `name` stores into its array.
pub(super) fn stored_args<'a>(name: &str, args: &'a [ExprId]) -> &'a [ExprId] {
    match name {
        "push" | "unshift" => args,
        "splice" => args.get(2..).unwrap_or(&[]),
        "fill" => args.get(..1).unwrap_or(&[]),
        _ => &[],
    }
}

/// The method `m` when `e` reads `Array.prototype.m`, called through
/// `.call` (§20.2.3.3) on the array its first argument names.
pub(super) fn borrowed(ast: &Ast, e: ExprId) -> Option<&str> {
    let Expr::Member { obj, name } = ast.get_expr(e) else {
        return None;
    };
    let Expr::Member { obj, name: proto } = ast.get_expr(*obj) else {
        return None;
    };
    let is_array = matches!(ast.get_expr(*obj), Expr::Ident(a) if a == "Array");
    (is_array && proto == "prototype").then_some(name.as_str())
}
