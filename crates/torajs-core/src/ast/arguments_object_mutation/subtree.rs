use super::super::{Ast, Expr, ExprId};

/// Whether an identifier `pred` accepts appears anywhere under `eid`.
pub(super) fn subtree_has_ident(ast: &Ast, eid: ExprId, pred: &dyn Fn(&str) -> bool) -> bool {
    match ast.get_expr(eid) {
        Expr::Ident(n) => pred(n),
        _ => super::super::desugar_with::walk::expr_children(ast, eid)
            .into_iter()
            .any(|c| subtree_has_ident(ast, c, pred)),
    }
}
