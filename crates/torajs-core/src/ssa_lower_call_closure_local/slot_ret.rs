//! The lowering half of `check_type_of_call::fn_slot_ret`: a call
//! through a census-recorded fn-typed slot that the checker typed
//! `any` (`FaceSlots::ret_any`) answers the boxed value it got back,
//! unconverted.
//!
//! The boxed-entry lanes ask [`ret_face`] for the type to convert to.
//! A lane that is not the boxed entry (a `.call` / `.apply` replay, a
//! typed direct call) produces a typed value, and [`settle`] boxes it,
//! so the value always has the representation the checker recorded
//! for the call.

use crate::ast::ExprId;
use crate::ssa::{Operand, Type};
use crate::ssa_lower::LowerCtx;

/// The return type a boxed-entry call's answer converts to: the
/// slot's declared one, or `any` when the checker typed the call so.
pub(super) fn ret_face(ctx: &LowerCtx<'_>, eid: ExprId, user_sig_id: crate::ssa::SigId) -> Type {
    if ctx.ast.face_slots.ret_any.contains(&eid) {
        Type::Any
    } else {
        ctx.fn_sigs[user_sig_id.0 as usize].1
    }
}

/// Does call `eid` read what a function in a `=> void` slot hands
/// back? The checker typed it `any`, and only the boxed entry returns
/// the value: the native one is called as returning nothing.
pub(crate) fn reads_void_face(ctx: &LowerCtx<'_>, eid: ExprId, sig: crate::ssa::SigId) -> bool {
    ctx.fn_sigs[sig.0 as usize].1 == Type::Void && ctx.ast.face_slots.ret_any.contains(&eid)
}

/// The call's result in the representation its checker type names.
pub(crate) fn settle(ctx: &mut LowerCtx<'_>, eid: ExprId, op: Operand) -> Operand {
    if !ctx.ast.face_slots.ret_any.contains(&eid) || ctx.operand_ty(&op) == Type::Any {
        return op;
    }
    ctx.box_to_any(op)
}

/// The boxed-entry call through a property or return slot of the
/// census (`Ast::face_slots`), `env_ptr` the closure it holds and
/// `this` the boxed receiver of a member call: the adapter unboxes per
/// the stored value's own face, and the answer converts to the type the
/// checker gave the call.
pub(crate) fn emit_face_slot_call(
    ctx: &mut LowerCtx<'_>,
    (eid, user_sig_id): (ExprId, crate::ssa::SigId),
    env_ptr: Operand,
    this: Option<Operand>,
    args: &[ExprId],
) -> Operand {
    let ret_ty = ret_face(ctx, eid, user_sig_id);
    let packed = crate::ssa_lower_any_method_call::pack_any_argv(ctx, args);
    super::emit_variadic_call_ret(ctx, env_ptr, this, packed, args.len() as i64, ret_ty)
}

/// [`emit_face_slot_call`] for a callee held as a bare code address
/// (`fn_ptr`, a `FnSig`): the fn object of the function it points at,
/// found by the address, takes the call through the same boxed entry.
pub(crate) fn emit_fnsig_face_slot_call(
    ctx: &mut LowerCtx<'_>,
    (eid, sig): (ExprId, crate::ssa::SigId),
    fn_ptr: Operand,
    this: Option<Operand>,
    args: &[ExprId],
) -> Operand {
    let cell =
        crate::ssa_lower_call_fn_cell::dynamic::dynamic_fn_value_cell_borrowed(ctx, None, fn_ptr);
    let passed = &args[..crate::ast::source_argc(ctx.ast, eid, args)];
    emit_face_slot_call(ctx, (eid, sig), cell, this, passed)
}
