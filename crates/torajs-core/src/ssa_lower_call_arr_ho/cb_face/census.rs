//! Which callbacks a lane reads out of a slot of the face census.

use crate::ast::{Expr, ExprId};
use crate::ssa::Type;
use crate::ssa_lower::LowerCtx;

/// Is `cb` read out of a slot of the face census, whose own calls ride
/// the boxed entry? Such a slot may hold a function of another face, or
/// a callable that is no closure cell at all (a Proxy over a function,
/// a class object, stored as it is from an `any` value): it has no
/// entry word to jump to, and the variadic kernel the argv face calls
/// through takes that value's own [[Call]].
pub(crate) fn census_callback(ctx: &LowerCtx<'_>, cb: ExprId, fn_ty: Type) -> bool {
    matches!(fn_ty, Type::Closure(_)) && census_read(ctx, ctx.peel_as_wrappers(cb))
}

fn census_read(ctx: &LowerCtx<'_>, e: ExprId) -> bool {
    let census = &ctx.ast.face_slots;
    match ctx.ast.get_expr(e) {
        Expr::Ident(n) => crate::ssa_lower_call_closure_local::boxed_entry_binding(ctx, n),
        Expr::Member { obj, name } => {
            crate::ssa_lower_call_struct_method_dispatch::field_sig::is_face_slot_field(
                ctx, *obj, name,
            )
        }
        Expr::Index { obj, .. } => ctx
            .expr_types
            .get(obj)
            .is_some_and(|t| crate::check::face_slots::elem_hit(census, t)),
        Expr::Call { callee, .. } => {
            !census.rets.is_empty()
                && crate::check::face_slots::ret_bodies(ctx.expr_types, ctx.ast, *callee)
                    .iter()
                    .any(|g| census.rets.contains(g))
        }
        &Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => census_read(ctx, then_branch) || census_read(ctx, else_branch),
        &Expr::Nullish { lhs, rhs } => census_read(ctx, lhs) || census_read(ctx, rhs),
        _ => false,
    }
}
