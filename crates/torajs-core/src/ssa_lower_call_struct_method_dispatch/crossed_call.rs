//! A call of a function-valued field through a receiver of a class
//! type that may hold an instance of another class laying the field
//! out elsewhere (`LowerCtx::crossed_recv`): the field reads by name
//! from the instance, and the closure it answers runs through its boxed
//! entry with the receiver as `this`, as a face slot's does.

use crate::ast::ExprId;
use crate::ssa::{Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_member_obj_field::exotic_read::foreign::view_read;

/// `obj.name(args)` for the field of type `field_ty` at `offset` in
/// the receiver's own layout, `recv_op` the lowered `obj`; `None` (the
/// receiver parked for the next arm) for a field no closure call reads.
pub(super) fn crossed_call(
    ctx: &mut LowerCtx<'_>,
    (eid, obj, recv_op): (ExprId, ExprId, Operand),
    (offset, field_ty): (u64, Type),
    name: &str,
    args: &[ExprId],
) -> Option<Operand> {
    let Type::Closure(sig) = field_ty else {
        ctx.redispatch_lowered = Some((obj, recv_op));
        return None;
    };
    let (env, _) = view_read(ctx, obj, recv_op, (offset, field_ty), name)
        .expect("a crossed receiver reads its field by name");
    let tok = ctx.push_throw_temp(env, field_ty);
    let this = ctx.box_to_any(recv_op);
    let passed = &args[..crate::ast::source_argc(ctx.ast, eid, args)];
    let v = crate::ssa_lower_call_closure_local::emit_face_slot_call(
        ctx,
        (eid, sig),
        env,
        Some(this),
        passed,
    );
    ctx.pop_throw_temp(tok);
    ctx.emit_drop_value(env, field_ty);
    Some(v)
}
