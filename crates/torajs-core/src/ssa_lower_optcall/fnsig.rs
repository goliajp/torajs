//! The guarded optional call through a bare function pointer.

use super::*;
use crate::ssa::{IPred, SigId};

/// `g?.(args)` with `g: F | null` (or `| undefined`) held as a bare
/// code address: a nullish `g` short-circuits to `undefined` without
/// evaluating the arguments, any other is called through its own
/// signature (the checker checked the arguments against it) and the
/// result boxed. A FnSig slot spells `null` as NULL and `undefined` as
/// the Str undefined cell.
pub(super) fn lower(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    v: Operand,
    sig: SigId,
    args: &[ExprId],
) -> Operand {
    // the result boxes into `any`, and a bare code address with no
    // static origin has no cell to box (a plain call of the same callee
    // into `any` stops at the same place)
    if let Type::FnSig(_) = ctx.fn_sigs[sig.0 as usize].1 {
        panic!(
            "ssa-lower: an optional call whose callee returns a plain function value \
             (`g?.(x)` with `g: ((x) => F) | null`, `F` a function type): the returned code \
             address has no closure cell to box into `any`"
        );
    }
    let res_slot = ctx.alloca_in_entry(Type::Any, Some("__optcall_fn"));
    let is_null = ctx.cmp(IPred::Eq, v, Operand::ConstPtrNull);
    let undef_sym = crate::ssa_lower_intrinsics_str_b::STR_UNDEF_CELL_SYM.to_string();
    let undef = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::GlobalRef(undef_sym),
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
    let ret = crate::ssa_lower_call_fn_indirect::emit_fnsig_callee(ctx, eid, v, sig, args);
    // the call's result is an owned temp the box takes over
    let boxed = match ctx.fn_sigs[sig.0 as usize].1 {
        Type::Void => emit_undef_box(ctx),
        _ => ctx.box_to_any(ret),
    };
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
