//! A write through a receiver of a class type that may hold an
//! instance of another class laying the field out elsewhere
//! (`LowerCtx::crossed_recv`): the any-lane [[Set]] finds the field by
//! name in the instance's own layout. A heap value the checker
//! admitted into the field goes into that slot
//! (`__torajs_any_member_set_admitted`), where the instance's own typed
//! readers look; the plain lane would keep it in the declared-field
//! shadow, which only by-name readers see.

use crate::ast::ExprId;
use crate::ssa::{Operand, Type};
use crate::ssa_lower::LowerCtx;

/// `obj.field = value` with `obj` (the expression `obj_expr`) lowered
/// to `obj_val`.
pub(crate) fn lower_crossed_assign(
    ctx: &mut LowerCtx<'_>,
    (eid, obj_expr): (ExprId, ExprId),
    obj_val: Operand,
    field: &str,
    value: ExprId,
) -> Operand {
    let boxed = ctx.box_to_any(obj_val);
    let v_raw = ctx.lower_expr(value);
    let v_ty = ctx.operand_ty(&v_raw);
    let heap = v_ty.is_refcounted() && !matches!(v_ty, Type::Str | Type::Substr | Type::Any);
    if !heap || !ctx.crossed_recv(obj_expr, Some(field)) {
        let v = (value, v_raw);
        return super::lower_dynobj_assign_value(ctx, eid, boxed, field, v, &None, false);
    }
    let transfers = ctx.expr_transfers_ownership(value);
    // the slot takes its own +1, as the plain lane's heap arm does
    ctx.emit_arr_mark_kind(&v_raw);
    ctx.emit_rc_inc(v_raw);
    let (tag_op, val_op) = if crate::ssa_lower_nullable_guard::holds_undef_cell(ctx, value, v_ty) {
        ctx.heap_slot_tag_value(v_raw)
    } else {
        (Operand::ConstI64(4), v_raw)
    };
    let key_str = ctx.intern_string_literal(field);
    emit_admitted_set(ctx, boxed, key_str, tag_op, val_op);
    if !transfers {
        ctx.emit_owned_result_inc(v_raw, v_ty);
    }
    ctx.owned_member_reads.insert(eid);
    v_raw
}

/// The admitted write of the heap value `(tag, val)`, its slot's +1
/// taken, under the key `key` through the boxed receiver `boxed`.
pub(crate) fn emit_admitted_set(
    ctx: &mut LowerCtx<'_>,
    boxed: Operand,
    key: crate::ssa::ValueId,
    tag: Operand,
    val: Operand,
) {
    let entry = ctx.fn_table[crate::ssa_lower_intrinsics_any_cast::ADMITTED_SET];
    // the entry's last operand is the goal (a refusal throws when it is
    // non-zero), where the ordinary kernels take a hint
    let strict = i64::from(!crate::ssa_lower_set_flavor::cur_fn_is_sloppy(ctx));
    super::emit_any_member_set_dyn(ctx, entry, boxed, key, strict, tag, val, &None, false);
}
