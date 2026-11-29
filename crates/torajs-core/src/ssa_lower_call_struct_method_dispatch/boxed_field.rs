//! A field call that takes the stored function's boxed entry: a
//! rest-tail field, a field of the face census, and a call handing a
//! function argument of another face (`FaceSlots::boxed_calls`).

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_call_closure_local as local;

/// The boxed-entry call of the function stored at `offset` of
/// `recv_op`, typed `field_ty`. A closure is called through its own
/// boxed entry, a bare pointer of a recorded call through its fn
/// object's; None for any other field.
pub(super) fn emit(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    recv_op: Operand,
    (offset, field_ty): (u64, Type),
    args: &[ExprId],
    is_variadic: bool,
) -> Option<Operand> {
    let (sig, ptr_ty) = match field_ty {
        Type::Closure(sig) => (sig, Type::Ptr),
        Type::FnSig(sig) if ctx.ast.face_slots.boxed_calls.contains(&eid) => (sig, field_ty),
        _ => return None,
    };
    let load = InstKind::Load(ptr_ty, recv_op, offset);
    let callee = Operand::Value(ctx.f.append_inst(ctx.cur_block, load, ptr_ty, None));
    if ptr_ty != Type::Ptr {
        let this = ctx.box_to_any(recv_op);
        let call = (eid, sig);
        return Some(local::emit_fnsig_face_slot_call(
            ctx,
            call,
            callee,
            Some(this),
            args,
        ));
    }
    let passed = &args[..crate::ast::source_argc(ctx.ast, eid, args)];
    if is_variadic {
        return Some(local::emit_variadic_boxed_call(ctx, callee, sig, passed));
    }
    // the member call's receiver is the callee's `this` (§13.3.6.1),
    // which a method stored in the slot reads
    let this = ctx.box_to_any(recv_op);
    Some(local::emit_face_slot_call(
        ctx,
        (eid, sig),
        callee,
        Some(this),
        passed,
    ))
}
