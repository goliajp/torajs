use super::super::{Ast, Expr, ExprId};

/// The `.match` / `.exec` callee id of `init`, when `init` is such a
/// call. `matchAll` is deliberately absent: its elements are separate
/// arrays produced by the iterator, not this call's result.
pub(super) fn regex_result_callee(ast: &Ast, init: ExprId) -> Option<ExprId> {
    let Expr::Call { callee, .. } = ast.get_expr(init) else {
        return None;
    };
    let Expr::Member { name, .. } = ast.get_expr(*callee) else {
        return None;
    };
    match name.as_str() {
        "match" | "exec" => Some(*callee),
        _ => None,
    }
}
