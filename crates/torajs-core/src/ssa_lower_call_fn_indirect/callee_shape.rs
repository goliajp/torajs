//! What shape a callee of [`super::try_lower`] has: a choice, an
//! assertion, an element or a call of the face census.

use crate::ast::{Expr, ExprId};
use crate::ssa::Operand;
use crate::ssa_lower::LowerCtx;

/// Is `obj` an array whose function elements some store handed a
/// value of another face (`Ast::face_slots`)?
pub(super) fn elem_face_slot(ctx: &LowerCtx<'_>, obj: ExprId) -> bool {
    ctx.expr_types
        .get(&obj)
        .is_some_and(|t| crate::check::face_slots::elem_hit(&ctx.ast.face_slots, t))
}

/// The operand of a non-null assertion callee (`hs.at(i)!(x)`).
pub(super) fn nonnull_inner(ctx: &LowerCtx<'_>, callee: ExprId) -> Option<ExprId> {
    match ctx.ast.get_expr(callee) {
        Expr::As { expr, ty_ann } if ty_ann == "__nonnull__" => Some(*expr),
        _ => None,
    }
}

/// A choice among values (`c ? f : g`, `f || g`, `f ?? g`): no
/// Reference, so the chosen function is called with an undefined
/// `this`, as a comma expression's is.
pub(super) fn is_choice(ctx: &LowerCtx<'_>, callee: ExprId) -> bool {
    matches!(
        ctx.ast.get_expr(callee),
        Expr::Ternary { .. }
            | Expr::Nullish { .. }
            | Expr::BinOp {
                op: crate::ast::BinOp::LAnd | crate::ast::BinOp::LOr,
                ..
            }
    )
}

/// A call of a function or method that returns a value of another
/// face than its declared return (`Ast::face_slots`), behind `!` too:
/// the boxed entry, as for a binding that holds it.
pub(super) fn ret_face_call(
    ctx: &mut LowerCtx<'_>,
    (eid, user_sig_id): (ExprId, crate::ssa::SigId),
    callee: ExprId,
    callee_op: Operand,
    args: &[ExprId],
) -> Option<Operand> {
    let peeled = crate::check::face_slots::peel_nonnull(ctx.ast, callee);
    if !ctx.ast.face_slots.rets.is_empty()
        && let Expr::Call { callee: f, .. } = ctx.ast.get_expr(peeled)
        && crate::check::face_slots::ret_bodies(ctx.expr_types, ctx.ast, *f)
            .iter()
            .any(|g| ctx.ast.face_slots.rets.contains(g))
    {
        crate::ssa_lower_nullable_guard::emit_undefable_heap_guard(ctx, callee, &callee_op);
        let passed = &args[..crate::ast::source_argc(ctx.ast, eid, args)];
        return Some(crate::ssa_lower_call_closure_local::emit_face_slot_call(
            ctx,
            (eid, user_sig_id),
            callee_op,
            None,
            passed,
        ));
    }
    None
}
