//! `o.m?.(args)` where `m` is an optional function field of a struct
//! or class instance (`m?: () => R`, `m?(): R`).
//!
//! The slot is read once: NULL or the generic undefined cell answers
//! `undefined` without evaluating the arguments; anything else is the
//! typed field call the plain `o.m(args)` makes, with `o` as its
//! receiver (§13.3.9.1: the this value comes from the callee's
//! reference). Calling the slot's value through the any-call runtime
//! instead loses the receiver, which a method stored there reads.

use super::*;
use crate::ast::Expr;
use crate::check::Type as CType;
use crate::ssa_lower::OBJ_HEADER_SIZE;

pub(super) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    callee: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    let Expr::Member { obj, name } = ctx.ast.get_expr(callee) else {
        return None;
    };
    let (obj, name) = (*obj, name.clone());
    if !matches!(ctx.expr_types.get(&callee), Some(CType::Nullable(f, _)) if matches!(**f, CType::Function(..)))
    {
        return None;
    }
    crate::ssa_lower_call_struct_method_dispatch::field_sig::callable_field_is_variadic(
        ctx, obj, callee, &name,
    )?;
    // a receiver holding the undefined cell has no slot to read: GetValue
    // throws first (§7.1.18), as for `o.m(args)`
    crate::ssa_lower_call_undef_recv::arm(ctx, callee, args);
    let recv = ctx.lower_expr(obj);
    let Some((offset, slot_ty)) = callable_slot(ctx, &recv, &name) else {
        ctx.redispatch_lowered = Some((obj, recv));
        return None;
    };
    let (Type::FnSig(sig) | Type::Closure(sig)) = slot_ty else {
        unreachable!("a callable slot")
    };
    let slot = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(slot_ty, recv, offset),
        slot_ty,
        None,
    );
    let nullish = emit_nullish_cond(ctx, &Operand::Value(slot), &slot_ty);
    Some(guarded(ctx, (eid, obj, callee, args), recv, nullish, sig))
}

/// The branch on the slot's value: undefined on a miss, the field call
/// on a hit; the receiver is released at the join.
fn guarded(
    ctx: &mut LowerCtx<'_>,
    (eid, obj, callee, args): (ExprId, ExprId, ExprId, &[ExprId]),
    recv: Operand,
    nullish: Operand,
    sig: crate::ssa::SigId,
) -> Operand {
    // an owned receiver is live across the arguments and the call
    let recv_tok = ctx.park_owned_temp(obj, &recv);
    let res_slot = ctx.alloca_in_entry(Type::Any, Some("__optcall_field"));
    let null_blk = ctx.f.add_block();
    let hit_blk = ctx.f.add_block();
    let after = ctx.f.add_block();
    let cb = ctx.cur_block;
    ctx.f.set_term(
        cb,
        Terminator::CondBr {
            cond: nullish,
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
    let boxed = hit(ctx, (eid, obj, callee, args), recv, sig);
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(boxed, Operand::Value(res_slot), 0),
    );
    ctx.proofs.leave_cond();
    let hb = ctx.cur_block;
    ctx.f.set_term(hb, Terminator::Br(after));
    ctx.cur_block = after;
    ctx.unpark_owned_temp(recv_tok);
    ctx.release_owned_temp(obj, &recv);
    let r = ctx.f.append_inst(
        after,
        InstKind::Load(Type::Any, Operand::Value(res_slot), 0),
        Type::Any,
        None,
    );
    Operand::Value(r)
}

/// The hit: the plain field call, boxed.
fn hit(
    ctx: &mut LowerCtx<'_>,
    (eid, obj, callee, args): (ExprId, ExprId, ExprId, &[ExprId]),
    recv: Operand,
    sig: crate::ssa::SigId,
) -> Operand {
    // the plain field call re-reads the slot off the receiver it is
    // handed back, so the receiver evaluates once
    ctx.redispatch_lowered = Some((obj, recv));
    let hit = crate::ssa_lower_call_struct_method_dispatch::try_lower(ctx, eid, callee, args)
        .unwrap_or_else(|| crate::ssa_lower_call::dispatch(ctx, eid, callee, args));
    match (ctx.operand_ty(&hit), &ctx.fn_sigs[sig.0 as usize].1) {
        (Type::Any, _) => hit,
        (_, Type::Void) => emit_undef_box(ctx),
        _ => ctx.box_to_any(hit),
    }
}

/// The field's offset and SSA type, when the receiver is a struct
/// whose slot `name` holds a code address or a closure.
fn callable_slot(ctx: &LowerCtx<'_>, recv: &Operand, name: &str) -> Option<(u64, Type)> {
    let Type::Obj(sid) = ctx.operand_ty(recv) else {
        return None;
    };
    let (i, ty) = ctx.struct_layouts[sid.0 as usize]
        .iter()
        .enumerate()
        .find(|(_, (n, _))| n == name)
        .map(|(i, (_, t))| (i, *t))?;
    matches!(ty, Type::FnSig(_) | Type::Closure(_))
        .then_some((OBJ_HEADER_SIZE + (i as u64) * 8, ty))
}
