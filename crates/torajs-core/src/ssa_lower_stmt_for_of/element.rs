//! The loop variable's value in the array for-of: the element read,
//! awaited under `for await`.

use crate::ssa::Operand;
use crate::ssa_lower::LowerCtx;

/// The loop variable's value for the element `elem_expr` (`src[i]`).
pub(super) fn element_value(
    ctx: &mut LowerCtx,
    elem_expr: crate::ast::ExprId,
    steps_await: bool,
) -> Operand {
    if steps_await {
        crate::ssa_lower_fn::suspend::await_sync_step(ctx, elem_expr)
    } else {
        ctx.lower_expr(elem_expr)
    }
}

/// Does the loop variable call through the boxed entry? A head some
/// store handed a value of another face
/// (`check_stmt_let_decl::fn_face_slot`) does, and so does a rest-tail
/// element type, as on a let binding: the slot carries only the
/// fixed-prefix sig, not the stored closure's arity.
pub(super) fn boxed_head(ctx: &LowerCtx, elem_expr: crate::ast::ExprId) -> bool {
    ctx.ast.face_mismatch_lets.contains(&elem_expr)
        || crate::ssa_lower_call_fn_indirect::rest_tail(ctx, elem_expr)
}
