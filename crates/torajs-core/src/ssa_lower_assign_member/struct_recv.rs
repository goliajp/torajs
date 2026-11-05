//! A member write through a receiver lowered to a struct cell.

use crate::ast::ExprId;
use crate::ssa::{Operand, StructId, Type};
use crate::ssa_lower::LowerCtx;

/// `obj.field = value` with `obj` lowered to `obj_val`, a cell of the
/// struct `sid`.
pub(super) fn lower_struct_recv_assign(
    ctx: &mut LowerCtx<'_>,
    (eid, obj, obj_val): (ExprId, ExprId, Operand),
    sid: StructId,
    field: &str,
    value: ExprId,
) -> Operand {
    // a struct cell the program reaches as `any` (`(p as any).a = v`:
    // the cast passes a heap source through wearing its SSA type) is an
    // any-lane write — the runtime's §10.1.9 [[Set]] fits the value
    // into the layout slot or keeps it in the field's sidecar, where
    // the typed store would have put the raw bits into the slot
    if matches!(ctx.expr_types.get(&obj), Some(crate::check::Type::Any)) {
        let boxed = ctx.box_to_any(obj_val);
        return crate::ssa_lower_assign_member_any::lower_dynobj_assign(
            ctx, eid, boxed, field, value, &None, false,
        );
    }
    let v = super::lower_obj_assign(ctx, eid, obj, obj_val, sid, field, value);
    // drop an owned receiver temp after the store; the assignment's
    // value holds its own stake
    if ctx.expr_owned_shape(obj) {
        ctx.emit_drop_value(obj_val, Type::Obj(sid));
    }
    v
}
