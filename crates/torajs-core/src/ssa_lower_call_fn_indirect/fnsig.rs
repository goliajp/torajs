//! The `Type::FnSig` callee arm of [`super::try_lower`]: a direct
//! CallIndirect through a code address, no env prefix.

use crate::ast::{Expr, ExprId, type_ann::marker};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// A FnSig callee value (`mk()(x)`, `none()!(x)`): the direct
/// CallIndirect, behind the nullish test when the value may be
/// `undefined` or `null`, which a FnSig slot spells with the generic
/// undefined cell and NULL (§13.3.6.1 throws a TypeError on calling
/// either).
pub(super) fn emit_value_callee(
    ctx: &mut LowerCtx<'_>,
    (eid, callee): (ExprId, ExprId),
    callee_op: Operand,
    sig_id: crate::ssa::SigId,
    args: &[ExprId],
) -> Operand {
    let value = match ctx.ast.get_expr(callee) {
        Expr::As { expr, ty_ann } if marker::is_nonnull(ty_ann) => *expr,
        _ => callee,
    };
    if matches!(
        ctx.expr_types.get(&value),
        Some(crate::check::Type::Nullable(_, _))
    ) {
        let raiser = ctx.intrinsics.heap_nullish_check;
        crate::ssa_lower_nullable_guard_emit::emit_inline_nullish_guard(
            ctx,
            &callee_op,
            raiser,
            &[crate::ssa_lower_binop_null_undef::UNDEF_CELL_SYM],
        );
    }
    if ctx.ast.face_slots.boxed_calls.contains(&eid) {
        return boxed_call(ctx, (eid, sig_id), callee_op, args);
    }
    emit_fnsig_callee(ctx, (eid, callee), callee_op, sig_id, args)
}

/// A call handing a function argument of another face to a bare
/// pointer (`FaceSlots::boxed_calls`): the pointer's fn object takes it
/// through its boxed entry, as a closure value does.
pub(super) fn boxed_call(
    ctx: &mut LowerCtx<'_>,
    call: (ExprId, crate::ssa::SigId),
    fn_ptr: Operand,
    args: &[ExprId],
) -> Operand {
    crate::ssa_lower_call_closure_local::emit_fnsig_face_slot_call(ctx, call, fn_ptr, None, args)
}

/// Emit direct CallIndirect for a `Type::FnSig` callee (no env prefix).
pub(crate) fn emit_fnsig_callee(
    ctx: &mut LowerCtx<'_>,
    (eid, callee): (ExprId, ExprId),
    callee_op: Operand,
    sig_id: crate::ssa::SigId,
    args: &[ExprId],
) -> Operand {
    let fn_ptr = match callee_op {
        Operand::Value(v) => v,
        _ => panic!("ssa-lower: fnsig callee must be an SSA value"),
    };
    let ret_ty = ctx.fn_sigs[sig_id.0 as usize].1;
    let target_params = ctx.fn_sigs[sig_id.0 as usize].0.clone();
    // Chunk 569 — args SHARE: no consume; owned temps release after.
    let mut temps = crate::ssa_lower_call_arg_temps::ArgTemps::new();
    // RC-4 F3 — Type::Any target param boxes a concrete arg (see
    // emit_closure_callee_with_this / arm-1 P0.5).
    let mut argv: Vec<Operand> = args
        .iter()
        .enumerate()
        .map(|(i, a)| {
            // the arg lowers against the param type (`lower_indirect_arg`)
            let raw =
                ctx.lower_indirect_arg(*a, target_params.get(i), (ctx.expr_types.get(&callee), i));
            temps.push(ctx, *a, raw);
            // RFC 20260707 chunk 626 — typed array into an Arr<Any>
            // param marks the block's elem kind (self-gating).
            if let Some(p) = target_params.get(i) {
                ctx.mark_arr_arg_for_any_param(*p, &raw);
            }
            // Boxing was the only conversion this lane carried; the
            // rest of the contract applies here for the same reasons.
            match target_params.get(i) {
                Some(&p) => crate::ssa_lower_call_arg_conv::emit_arg_conv(
                    ctx,
                    p,
                    *a,
                    raw,
                    &mut temps.coerce,
                ),
                None => raw,
            }
        })
        .collect();
    // T-28 — missing trailing Any args pad with ANY_UNDEF (see
    // pad_trailing_undef doc; short argv = garbage-register reads).
    crate::ssa_lower_call_terminal::pad_trailing_undef(ctx, eid, &target_params, &mut argv);
    if ret_ty == Type::Void {
        ctx.f.append_void(
            ctx.cur_block,
            InstKind::CallIndirect(
                crate::ssa::IndirectTag::transitional_user(),
                sig_id,
                Operand::Value(fn_ptr),
                argv,
            ),
        );
        temps.check_and_release(ctx);
        return Operand::ConstPtrNull;
    }
    let v = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::CallIndirect(
            crate::ssa::IndirectTag::transitional_user(),
            sig_id,
            Operand::Value(fn_ptr),
            argv,
        ),
        ret_ty,
        None,
    );
    temps.check_and_release(ctx);
    Operand::Value(v)
}
