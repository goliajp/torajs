//! The guarded optional call through a bare function pointer.

use super::*;
use crate::ssa::{GlobalTarget, RuntimeStatic};
use crate::ssa::{IPred, SigId};

/// `g?.(args)` with `g: F | null` (or `| undefined`) held as a bare
/// code address: a nullish `g` short-circuits to `undefined` without
/// evaluating the arguments, any other is called through its own
/// signature (the checker checked the arguments against it) and the
/// result boxed. A FnSig slot spells `null` as NULL and `undefined` as
/// the generic undefined cell.
pub(super) fn lower(
    ctx: &mut LowerCtx<'_>,
    (eid, callee): (ExprId, ExprId),
    v: Operand,
    sig: SigId,
    args: &[ExprId],
) -> Operand {
    let res_slot = ctx.alloca_in_entry(Type::Any, Some("__optcall_fn"));
    let is_null = ctx.cmp(IPred::Eq, v, Operand::ConstPtrNull);
    let undef = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::GlobalRef(GlobalTarget::Runtime(RuntimeStatic::UndefCell)),
        Type::Ptr,
        None,
    );
    let is_undef = ctx.cmp(IPred::Eq, v, Operand::Value(undef));
    let nullish = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::BinOp(crate::ssa::BinOp::Or, is_null, is_undef),
        Type::Bool,
        None,
    );
    let null_blk = ctx.f.add_block();
    let hit_blk = ctx.f.add_block();
    let after = ctx.f.add_block();
    let cb = ctx.cur_block;
    ctx.f.set_term(
        cb,
        Terminator::CondBr {
            cond: Operand::Value(nullish),
            then_blk: null_blk,
            else_blk: hit_blk,
        },
    );
    ctx.cur_block = null_blk;
    let undef_box = emit_undef_box(ctx);
    ctx.f.append_void(
        null_blk,
        InstKind::Store(undef_box, Operand::Value(res_slot), 0),
    );
    ctx.f.set_term(null_blk, Terminator::Br(after));
    ctx.cur_block = hit_blk;
    ctx.proofs.enter_cond();
    let boxed = boxed_hit(ctx, (eid, callee), v, sig, args);
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(boxed, Operand::Value(res_slot), 0),
    );
    ctx.proofs.leave_cond();
    let hb = ctx.cur_block;
    ctx.f.set_term(hb, Terminator::Br(after));
    ctx.cur_block = after;
    let r = ctx.f.append_inst(
        after,
        InstKind::Load(Type::Any, Operand::Value(res_slot), 0),
        Type::Any,
        None,
    );
    Operand::Value(r)
}

/// The call on the path where `v` is a function, its answer boxed.
fn boxed_hit(
    ctx: &mut LowerCtx<'_>,
    (eid, callee): (ExprId, ExprId),
    v: Operand,
    sig: SigId,
    args: &[ExprId],
) -> Operand {
    // a function argument of another face rides the fn object's boxed
    // entry, whose answer is already boxed when the call types `any`
    let ret = if ctx.ast.face_slots.boxed_calls.contains(&eid) {
        let call = (eid, sig);
        crate::ssa_lower_call_closure_local::emit_fnsig_face_slot_call(ctx, call, v, None, args)
    } else {
        crate::ssa_lower_call_fn_indirect::emit_fnsig_callee(ctx, (eid, callee), v, sig, args)
    };
    // the call's result is an owned temp the box takes over; a bare
    // function boxes as its fn object, which the call does not name
    match ctx.fn_sigs[sig.0 as usize].1 {
        _ if ctx.operand_ty(&ret) == Type::Any => ret,
        Type::Void => emit_undef_box(ctx),
        Type::FnSig(_) => {
            let cell =
                crate::ssa_lower_call_fn_cell::dynamic::dynamic_fn_value_cell(ctx, None, ret);
            ctx.box_to_any(cell)
        }
        _ => ctx.box_to_any(ret),
    }
}
