//! What shape a callee of [`super::try_lower`] has: a choice, an
//! assertion, an element or a call of the face census.

use crate::ast::{Expr, ExprId, type_ann::marker};
use crate::ssa::Operand;
use crate::ssa_lower::LowerCtx;

/// Is `obj` an array whose function elements some store handed a
/// value of another face (`Ast::face_slots`)?
pub(super) fn elem_face_slot(ctx: &LowerCtx<'_>, obj: ExprId) -> bool {
    ctx.expr_types
        .get(&obj)
        .is_some_and(|t| crate::check::face_slots::elem_hit(&ctx.ast.face_slots, t))
}

/// Is `e` typed as a function whose parameter list ends in a rest
/// parameter (`(...args: any[]) => R`)? Its SSA sig carries only the
/// fixed prefix, not the arity of the closure a slot of it holds.
pub(crate) fn rest_tail(ctx: &LowerCtx<'_>, e: ExprId) -> bool {
    matches!(
        ctx.expr_types.get(&e),
        Some(crate::check::Type::Function(ps, _))
            if matches!(ps.last(), Some(crate::check::Type::Rest(_)))
    )
}

/// The operand of a non-null assertion callee (`hs.at(i)!(x)`).
pub(super) fn nonnull_inner(ctx: &LowerCtx<'_>, callee: ExprId) -> Option<ExprId> {
    match ctx.ast.get_expr(callee) {
        Expr::As { expr, ty_ann } if marker::is_nonnull(ty_ann) => Some(*expr),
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

/// A call through an element of the census (`hs[i]()`, `hs.at(i)()`),
/// or one handing a function argument of another face to a value whose
/// declaration is out of sight (`FaceSlots::boxed_calls`): the boxed
/// entry, as for a property slot. `recv_base` is the element's array,
/// the call's `this`.
pub(super) fn boxed_entry_call(
    ctx: &mut LowerCtx<'_>,
    (eid, user_sig_id): (ExprId, crate::ssa::SigId),
    (callee, callee_op): (ExprId, Operand),
    args: &[ExprId],
    recv_base: Option<Operand>,
) -> Option<Operand> {
    if !ctx.ast.face_slots.boxed_calls.contains(&eid)
        && !crate::check::face_slots::elem_source(ctx.ast, callee)
            .is_some_and(|o| elem_face_slot(ctx, o))
    {
        return None;
    }
    crate::ssa_lower_nullable_guard::emit_undefable_heap_guard(ctx, callee, &callee_op);
    let this = recv_base.map(|b| ctx.box_to_any(b));
    let passed = &args[..crate::ast::source_argc(ctx.ast, eid, args)];
    Some(crate::ssa_lower_call_closure_local::emit_face_slot_call(
        ctx,
        (eid, user_sig_id),
        callee_op,
        this,
        passed,
    ))
}
