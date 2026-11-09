//! The await predicates the async generator's await lift
//! (`desugar_async_sm_rewrite`) and the module planner read.

use super::desugar_with::walk;
use super::{Ast, Expr, ExprId, Stmt};

/// `Some(inner)` when `eid` IS a parser-minted `await inner` read.
pub(super) fn await_inner(ast: &Ast, eid: ExprId) -> Option<ExprId> {
    if !ast.await_value_reads.contains(&eid) {
        return None;
    }
    match ast.get_expr(eid) {
        Expr::Member { obj, name } if name == "value" => Some(*obj),
        _ => None,
    }
}

pub(crate) fn stmt_has_await(ast: &Ast, s: &Stmt) -> bool {
    let mut found = false;
    super::desugar_async_sm_walk::visit_stmt_exprs(s, &mut |e| {
        found = found || expr_has_await(ast, e);
    });
    found
}

/// True when `eid`'s subtree holds any await read.
pub(super) fn expr_has_await(ast: &Ast, eid: ExprId) -> bool {
    if ast.await_value_reads.contains(&eid) {
        return true;
    }
    let mut found = false;
    super::desugar_async_sm_walk::visit_expr_children(ast, eid, &mut |c| {
        found = found || expr_has_await(ast, c);
    });
    found
}

/// Does the statement hold a suspend point — an await read, or a `for
/// await` (whose steps await without spelling one)?
pub(crate) fn stmt_suspends(ast: &Ast, s: &Stmt) -> bool {
    stmt_has_await(ast, s)
        || matches!(s, Stmt::ForOf { is_await: true, .. })
        || walk::stmt_children_ref(s)
            .into_iter()
            .any(|c| stmt_suspends(ast, c))
}
