//! `o.f++` / `--o.f` on a typed instance's `any` or `bigint` field: a
//! slot no inline add steps. Moved out of [`super`].

use super::Step;
use crate::ast::ExprId;
use crate::ssa::{Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_assign_member_field::guard::store_guarded;

/// An `any` slot holds a NaN-box: the value kernel runs ToNumeric once
/// and steps in the operand's own domain; a store the writable guard
/// stands in front of takes the any lane, whose [[Set]] runs after that
/// ToNumeric. A `bigint` slot steps as a BigInt binding does
/// (`super::bigint_field`).
pub(super) fn step_heap_field(
    ctx: &mut LowerCtx<'_>,
    (eid, target, obj): (ExprId, ExprId, ExprId),
    (obj_val, offset, field_ty): (Operand, u64, Type),
    field: &str,
    step: Step,
) -> Operand {
    // a `bigint` field a redefinition can make an accessor, or a write
    // shadow, is read through the any lane's [[Get]]; the checker types
    // such an update `any`
    use crate::ssa_lower_member_obj_field::exotic_read;
    let typed = ctx.expr_types.get(&eid) == Some(&crate::check::Type::BigInt);
    if field_ty == Type::BigInt && typed && !exotic_read::applies(ctx, Some(obj), field, field_ty) {
        return super::bigint_field::step_field(ctx, (eid, obj), (obj_val, offset), field, step);
    }
    if field_ty == Type::BigInt {
        return super::boxed_member_step(ctx, eid, target, obj_val, field, step);
    }
    if store_guarded(ctx, obj, field, field_ty) {
        return super::boxed_member_step(ctx, eid, target, obj_val, field, step);
    }
    crate::ssa_lower_post_incr_any::lower_any_field(ctx, eid, obj_val, offset, step)
}

/// The any lane's answer `v` to the update `eid`, as the checker typed
/// it: a `bigint` property's update (a static field, a class accessor)
/// answers a BigInt, owned, so the box is released. ToNumeric answers a
/// Number or a BigInt, and the checked cast refuses a Number aloud; a
/// property that can hold a Number is typed `any` and not cast.
pub(super) fn bigint_answer(ctx: &mut LowerCtx<'_>, eid: ExprId, v: Operand) -> Operand {
    if ctx.expr_types.get(&eid) != Some(&crate::check::Type::BigInt) {
        return v;
    }
    let b = ctx.coerce_any_to_bigint(v);
    ctx.emit_drop_value(v, Type::Any);
    ctx.owned_member_reads.insert(eid);
    b
}
