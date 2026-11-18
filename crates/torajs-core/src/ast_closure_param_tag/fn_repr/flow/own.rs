//! The expressions a statement evaluates itself.

use crate::ast::{ExprId, Stmt};

/// The expressions a statement evaluates itself, not through a nested
/// statement.
pub(super) fn own_exprs(s: &Stmt) -> Vec<ExprId> {
    match s {
        Stmt::Expr(e) | Stmt::Throw(e) | Stmt::Yield(e) | Stmt::Return(Some(e)) => vec![*e],
        Stmt::LetDecl { init, .. } | Stmt::UsingDecl { init, .. } => vec![*init],
        Stmt::YieldInto { value, .. } => vec![*value],
        Stmt::If { cond, .. } | Stmt::While { cond, .. } | Stmt::DoWhile { cond, .. } => {
            vec![*cond]
        }
        Stmt::Switch {
            scrutinee, cases, ..
        } => std::iter::once(*scrutinee)
            .chain(cases.iter().map(|c| c.value))
            .collect(),
        Stmt::For { cond, step, .. } => cond.iter().chain(step.iter()).copied().collect(),
        Stmt::ForOfSplitIter { parent, sep, .. } => vec![*parent, *sep],
        Stmt::ForOf {
            elem_expr,
            forin_obj,
            ..
        } => std::iter::once(*elem_expr).chain(*forin_obj).collect(),
        Stmt::ExportDecl {
            default_expr: Some(e),
            ..
        } => vec![*e],
        _ => Vec::new(),
    }
}
