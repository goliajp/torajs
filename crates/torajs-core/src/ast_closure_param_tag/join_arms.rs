//! The join round of [`super::tag_closure_arg_params`]'s fixpoint: a
//! fn-typed parameter read as one arm of a choice (`c ? p : h`,
//! `p ?? h`, `p || h`) whose other arm hands out a closure cell shares
//! the join's slot with that cell. Kept on the bare-pointer lane, the
//! join holds a code address on one arm and a cell on the other, and
//! no one reading of the slot calls both.

use std::collections::HashMap;

use super::push_child_stmts;
use crate::ast::desugar_async_sm_walk::{visit_expr_children, visit_stmt_exprs};
use crate::ast::{Ast, BinOp, Expr, ExprId, Stmt};

/// The fn-typed parameters, as `(function, index)`, that some choice in
/// their own function's body joins with an arm `shaped` answers for.
pub(super) fn join_arm_marks(
    ast: &Ast,
    fn_params: &HashMap<String, Vec<(usize, String)>>,
    shaped: &dyn Fn(ExprId) -> bool,
) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut decls: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = decls.pop() {
        push_child_stmts(s, &mut decls);
        let Stmt::FnDecl { name, body, .. } = s else {
            continue;
        };
        let Some(fps) = fn_params.get(name) else {
            continue;
        };
        for (a, b) in choices(ast, body) {
            for (arm, other) in [(a, b), (b, a)] {
                if let Expr::Ident(n) = ast.get_expr(peel(ast, arm))
                    && let Some((i, _)) = fps.iter().find(|(_, p)| p == n)
                    && shaped(other)
                {
                    out.push((name.clone(), *i));
                }
            }
        }
    }
    out
}

/// The arm pairs of every choice `body` evaluates in its own frame.
fn choices(ast: &Ast, body: &[Stmt]) -> Vec<(ExprId, ExprId)> {
    let mut roots: Vec<ExprId> = Vec::new();
    for s in body {
        visit_stmt_exprs(s, &mut |e| roots.push(e));
    }
    let mut out = Vec::new();
    while let Some(e) = roots.pop() {
        match ast.get_expr(e) {
            Expr::Ternary {
                then_branch,
                else_branch,
                ..
            } => out.push((*then_branch, *else_branch)),
            Expr::Nullish { lhs, rhs }
            | Expr::BinOp {
                op: BinOp::LOr,
                left: lhs,
                right: rhs,
            } => out.push((*lhs, *rhs)),
            _ => {}
        }
        visit_expr_children(ast, e, &mut |c| roots.push(c));
    }
    out
}

/// The operand a cast or a non-null assertion hands through.
fn peel(ast: &Ast, mut e: ExprId) -> ExprId {
    while let Expr::As { expr, .. } = ast.get_expr(e) {
        e = *expr;
    }
    e
}
