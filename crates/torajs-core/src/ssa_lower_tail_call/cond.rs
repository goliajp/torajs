//! `return c ? a : b` with a call in tail position in an arm.

use super::{site, takes_tail_calls};
use crate::ast::{Expr, ExprId};
use crate::ssa_lower::LowerCtx;

/// `return c ? a : b` with a call in tail position in either arm
/// (§15.10.2: both arms of a conditional are) lowers as
/// `if (c) return a; else return b;`, so each arm's call is a
/// `return`'s own.
pub(crate) fn lower_conditional_return(ctx: &mut LowerCtx<'_>, maybe: Option<ExprId>) -> bool {
    let Some(eid) = maybe else {
        return false;
    };
    let Expr::Ternary {
        cond,
        then_branch,
        else_branch,
    } = *ctx.ast.get_expr(eid)
    else {
        return false;
    };
    if !takes_tail_calls(ctx) || !(arm_calls(ctx, then_branch) || arm_calls(ctx, else_branch)) {
        return false;
    }
    let ret = |e| Box::new(crate::ast::Stmt::Return(Some(e)));
    ctx.lower_stmt(&crate::ast::Stmt::If {
        cond,
        then_branch: ret(then_branch),
        else_branch: Some(ret(else_branch)),
    });
    true
}

fn arm_calls(ctx: &LowerCtx<'_>, e: ExprId) -> bool {
    match *ctx.ast.get_expr(e) {
        Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => arm_calls(ctx, then_branch) || arm_calls(ctx, else_branch),
        _ => site(ctx, e).is_some(),
    }
}
