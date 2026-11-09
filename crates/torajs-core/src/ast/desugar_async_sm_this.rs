//! Who owns a `this` inside a body.
//!
//! An arrow's `this` is lexical (§8.3.4) and IS the body's. A function
//! EXPRESSION and an object-literal method own theirs (the parser
//! parks all three in `Expr::ArrowFn`, telling them apart through
//! `fn_expr_exprs` / `objlit_method_exprs` — the same split
//! `desugar_generators_rewrite` uses), so a walk for the body's own
//! `this` stops at them.

use super::desugar_with::walk;
use super::{Ast, Expr, ExprId, Stmt};

/// An `Expr::ArrowFn` that binds its own `this` at the call site: a
/// function expression or an object-literal method.
pub(super) fn owns_this(ast: &Ast, eid: ExprId) -> bool {
    ast.fn_expr_exprs.contains(&eid) || ast.objlit_method_exprs.contains(&eid)
}

/// Does the body read its own `this` anywhere — through arrows, not
/// into a nested function (`stmt_children_ref` stops at a `FnDecl`,
/// [`owns_this`] stops at an expression that binds its own)?
pub(super) fn reads_this(ast: &Ast, body: &[Stmt]) -> bool {
    body.iter().any(|s| stmt_reads_this(ast, s))
}

fn stmt_reads_this(ast: &Ast, s: &Stmt) -> bool {
    walk::stmt_exprs(s)
        .into_iter()
        .any(|e| expr_reads_this(ast, e))
        || walk::stmt_children_ref(s)
            .into_iter()
            .any(|c| stmt_reads_this(ast, c))
}

fn expr_reads_this(ast: &Ast, eid: ExprId) -> bool {
    match ast.get_expr(eid) {
        Expr::This => true,
        Expr::ArrowFn { .. } if owns_this(ast, eid) => false,
        Expr::ArrowFn { body, .. } => body.iter().any(|s| stmt_reads_this(ast, s)),
        _ => walk::expr_children(ast, eid)
            .into_iter()
            .any(|c| expr_reads_this(ast, c)),
    }
}
