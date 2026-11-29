//! The boxed variadic dispatch of a closure call: the args packed into
//! an `any` argv and handed to the closure's boxed dual entry, with or
//! without an explicit receiver.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

use super::coerce_any_result;

/// Does the call `eid` through the closure binding `callee_name`
/// (signature `user_sig_id`) take the boxed dual entry instead of the
/// static dispatch?
pub(super) fn rides_boxed_entry(
    ctx: &LowerCtx<'_>,
    callee_name: &str,
    (eid, args): (ExprId, &[ExprId]),
    user_sig_id: crate::ssa::SigId,
) -> bool {
    use super::bindings::{
        global_argv_face_binding, global_fnsig_mismatch_binding, global_variadic_value_binding,
    };
    ctx.variadic_locals.contains(callee_name)
        || global_argv_face_binding(ctx, callee_name)
        || global_variadic_value_binding(ctx, callee_name)
        || global_fnsig_mismatch_binding(ctx, callee_name)
        || super::any_into_obj_slot(ctx, args, user_sig_id)
        || super::slot_ret::reads_void_face(ctx, eid, user_sig_id)
        || ctx.ast.face_slots.boxed_calls.contains(&eid)
}

pub(super) fn lower_variadic_call(
    ctx: &mut LowerCtx<'_>,
    info: &crate::ssa_lower::LocalInfo,
    ret_ty: Type,
    args: &[ExprId],
    this_arg: Option<ExprId>,
) -> Operand {
    let env_ptr = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(info.ty, Operand::Value(info.slot), 0),
        info.ty,
        None,
    );
    // the thisArg evaluates ahead of the args (§20.2.3.3); `box_to_any`
    // is RC-neutral, so a fresh-owned thisArg releases after the call
    let this = this_arg.map(|t| {
        let op = ctx.lower_expr(t);
        let ty = ctx.operand_ty(&op);
        let fresh = ty.is_refcounted() && ctx.expr_is_fresh_owned(t);
        (ctx.box_to_any_from_expr(t, op), op, ty, fresh)
    });
    let packed = crate::ssa_lower_any_method_call::pack_any_argv(ctx, args);
    let argc = args.len() as i64;
    let out = emit_variadic_call_ret(
        ctx,
        Operand::Value(env_ptr),
        this.as_ref().map(|t| t.0),
        packed,
        argc,
        ret_ty,
    );
    if let Some((_, op, ty, true)) = this {
        ctx.emit_drop_value(op, ty);
    }
    out
}

/// Shared boxed-dual-entry emit for a variadic-annotated callable
/// slot — the local-binding arm above and the struct-field
/// member-call arm ([`crate::ssa_lower_call_struct_method_dispatch`])
/// both land here once they've loaded the closure env.
pub(crate) fn emit_variadic_boxed_call(
    ctx: &mut LowerCtx<'_>,
    env_ptr: Operand,
    user_sig_id: crate::ssa::SigId,
    args: &[ExprId],
) -> Operand {
    let packed = crate::ssa_lower_any_method_call::pack_any_argv(ctx, args);
    emit_variadic_call_conv(ctx, env_ptr, None, packed, args.len() as i64, user_sig_id)
}

/// The call + return-conversion half of the boxed variadic dispatch,
/// shared by the ExprId-packing entry above and the value-packing
/// HOF-loop entry ([`crate::ssa_lower_call_arr_ho_loop`]'s argv-face
/// downgrade): `closure_call_variadic(env, argv, argc)`
/// → release the slots the packer boxed → throw check → unbox per
/// the callee's declared return type. With `this_arg` the call rides
/// `closure_call_with_this(env, this, argv, argc)` — the explicit-
/// receiver twin — so a promoted callee gets the caller's receiver
/// rather than the `undefined` the receiver-less kernel seeds.
pub(crate) fn emit_variadic_call_conv(
    ctx: &mut LowerCtx<'_>,
    env_ptr: Operand,
    this_arg: Option<Operand>,
    packed: crate::ssa_lower_any_argv::AnyArgv,
    argc: i64,
    user_sig_id: crate::ssa::SigId,
) -> Operand {
    let (_, ret_ty) = ctx.fn_sigs[user_sig_id.0 as usize];
    emit_variadic_call_ret(ctx, env_ptr, this_arg, packed, argc, ret_ty)
}

/// [`emit_variadic_call_conv`] with the return type to convert to
/// given by the caller.
pub(super) fn emit_variadic_call_ret(
    ctx: &mut LowerCtx<'_>,
    env_ptr: Operand,
    this_arg: Option<Operand>,
    packed: crate::ssa_lower_any_argv::AnyArgv,
    argc: i64,
    ret_ty: Type,
) -> Operand {
    let call = match this_arg {
        Some(this) => InstKind::Call(
            ctx.intrinsics.closure_call_with_this,
            vec![
                env_ptr,
                this,
                Operand::Value(packed.argv),
                Operand::ConstI64(argc),
            ],
        ),
        None => InstKind::Call(
            ctx.intrinsics.closure_call_variadic,
            vec![
                env_ptr,
                Operand::Value(packed.argv),
                Operand::ConstI64(argc),
            ],
        ),
    };
    let result = ctx.f.append_inst(ctx.cur_block, call, Type::Any, None);
    packed.release(ctx);
    ctx.emit_throw_check(None);
    coerce_any_result(ctx, result, ret_ty)
}
