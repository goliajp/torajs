//! `return c ? a : b` with a call in tail position in an arm, and the
//! entry for every `return` whose value has one in a tail position
//! other than the value itself: an arm of a conditional, or the right
//! operand of `&&`, `||`, `??` or of a comma (`logical`), nested in
//! any order.

use super::logical::{lower_short_circuit_return, tail_call_in};
use super::takes_tail_calls;
use crate::ast::{Expr, ExprId};
use crate::ssa_lower::LowerCtx;

/// `return c ? a : b` with a call in tail position in either arm
/// (§15.10.2: both arms of a conditional are) lowers as
/// `if (c) return a; else return b;`, so each arm's call is a
/// `return`'s own; a short-circuit operator or a comma with one on its
/// right lowers as [`super::logical`] says.
pub(crate) fn lower_join_return(ctx: &mut LowerCtx<'_>, maybe: Option<ExprId>) -> bool {
    let Some(eid) = maybe else {
        return false;
    };
    if lower_short_circuit_return(ctx, eid) {
        return true;
    }
    let Expr::Ternary {
        cond,
        then_branch,
        else_branch,
    } = *ctx.ast.get_expr(eid)
    else {
        return false;
    };
    if !takes_tail_calls(ctx) || !(tail_call_in(ctx, then_branch) || tail_call_in(ctx, else_branch))
    {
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
