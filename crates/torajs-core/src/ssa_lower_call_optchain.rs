//! The guard half of `a?.m(args)` — §13.3.9's short circuit.
//!
//! `desugar_optchain_calls` already said the other half: the callee is
//! an ordinary `Member` read by the time lowering sees it, so every
//! dispatch lane answers the hit branch as written. What it recorded in
//! `OptChains::calls` is what this lane puts back — the base is
//! evaluated ONCE, and when it is nullish the whole chain answers
//! `undefined` without the arguments ever being evaluated.
//!
//! The arguments living inside the hit block is the part that is easy
//! to lose: §13.3.9 short-circuits the chain, not just the call, so
//! `o?.g(sideEffect())` on a nullish `o` must not run `sideEffect()`.
//! Re-entering the cascade from inside that block is what buys it.
//!
//! The base is lowered here and PARKED, so the member callee's own
//! receiver read consumes it rather than evaluating it a second time —
//! the same protocol the declining dispatchers use. It is parked under
//! the base's own ExprId because the callee reads it through the
//! non-null assertion the desugar wrapped it in, and that assertion
//! lowers by lowering its inner.

use crate::ast::{Expr, ExprId};
use crate::ssa::{BlockId, InstKind, Operand, Terminator, Type, ValueId};
use crate::ssa_lower::{LowerCtx, intern_arr_layout};
use crate::ssa_lower_optindex::emit_nullish_cond;

/// Claim a call the desugar marked as an optional chain, or as an
/// optional call on a member (`o.m?.(args)`, whose callee guard keeps
/// `o` as the receiver). `None` for every ordinary call, and for an
/// optional call whose callee is statically a method, so the cascade
/// continues.
pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    callee: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    let Some(&base) = ctx.ast.optchain.calls.get(&eid) else {
        return crate::ssa_lower_optcall::try_lower_member(ctx, eid, callee, args);
    };

    let recv = ctx.lower_expr(base);
    let recv_ty = ctx.operand_ty(&recv);
    let res_slot = ctx.alloca_in_entry(Type::Any, Some("__optchain_call"));
    let nullish = emit_nullish_cond(ctx, &recv, &recv_ty);

    let null_blk = ctx.f.add_block();
    let hit_blk = ctx.f.add_block();
    let after = ctx.f.add_block();
    let cur = ctx.cur_block;
    ctx.f.set_term(
        cur,
        Terminator::CondBr {
            cond: nullish,
            then_blk: null_blk,
            else_blk: hit_blk,
        },
    );

    ctx.cur_block = null_blk;
    short_circuit(ctx, eid, args, res_slot, after);

    // Hit — an ordinary member call, arguments and all.
    ctx.cur_block = hit_blk;
    ctx.redispatch_lowered = Some((base, recv));
    hit_branch(ctx, (eid, callee, args), res_slot, after);

    ctx.cur_block = after;
    let r = ctx.f.append_inst(
        after,
        InstKind::Load(Type::Any, Operand::Value(res_slot), 0),
        Type::Any,
        None,
    );
    Some(Operand::Value(r))
}

/// Short circuit — the chain's value, and nothing else runs.
fn short_circuit(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    args: &[ExprId],
    res_slot: ValueId,
    after: BlockId,
) {
    if ctx.ast.optchain.paren_calls.contains(&eid) {
        ctx.proofs.enter_cond();
        throw_calling_undefined(ctx, args);
        ctx.proofs.leave_cond();
    }
    let null_blk = ctx.cur_block;
    let undef = ctx.f.append_inst(
        null_blk,
        InstKind::BoxAny(5, Operand::ConstI64(0)),
        Type::Any,
        None,
    );
    ctx.f.append_void(
        null_blk,
        InstKind::Store(Operand::Value(undef), Operand::Value(res_slot), 0),
    );
    ctx.f.set_term(null_blk, Terminator::Br(after));
}

/// The hit branch: the call, boxed into the result slot.
fn hit_branch(
    ctx: &mut LowerCtx<'_>,
    (eid, callee, args): (ExprId, ExprId, &[ExprId]),
    res_slot: ValueId,
    after: BlockId,
) {
    // what a guard proves inside the hit branch does not hold past the join
    ctx.proofs.enter_cond();
    let hit_any = hit_value(ctx, eid, callee, args);
    ctx.proofs.leave_cond();
    // `lower` may have branched; the store belongs to whatever block
    // the call actually ended in.
    let hb = ctx.cur_block;
    ctx.f
        .append_void(hb, InstKind::Store(hit_any, Operand::Value(res_slot), 0));
    ctx.f.set_term(hb, Terminator::Br(after));
}

/// The hit branch's call, boxed.
fn hit_value(ctx: &mut LowerCtx<'_>, eid: ExprId, callee: ExprId, args: &[ExprId]) -> Operand {
    // The re-parent guard sits outside the cascade too; a hit branch
    // is an ordinary call.
    let hit = crate::ssa_lower_call_reparent_guard::try_lower(ctx, eid, callee, args)
        .unwrap_or_else(|| crate::ssa_lower_call::dispatch(ctx, eid, callee, args));
    let hit_ty = ctx.operand_ty(&hit);
    // boxed by what the call answers, not just its operand type: a
    // miss (`xs?.at(9)`, `xs?.pop()` on an empty array) answers the
    // in-band undefined of its slot family, which boxes as undefined
    if matches!(hit_ty, Type::Any) {
        hit
    } else {
        ctx.box_to_any_from_expr(eid, hit)
    }
}

/// `(o?.m)(args)` with a nullish `o`: the parenthesized chain is
/// `undefined`, the arguments still evaluate, and the call throws
/// (§13.3.6.1 steps 3-4, EvaluateCall step 5). The argument values
/// are dropped, but a spread still iterates its source (§13.3.8.1
/// ArgumentListEvaluation), so a spread list goes through the same
/// materialization a spread call uses.
fn throw_calling_undefined(ctx: &mut LowerCtx<'_>, args: &[ExprId]) {
    if args
        .iter()
        .any(|a| matches!(ctx.ast.get_expr(*a), Expr::Spread { .. }))
    {
        let arr = crate::ssa_lower_call_spread::build_args_arr(ctx, args);
        let arr_any_id = intern_arr_layout(ctx.arr_layouts, Type::Any);
        ctx.emit_drop_value(arr, Type::Arr(arr_any_id));
    } else {
        for &a in args {
            let op = ctx.lower_expr(a);
            ctx.release_owned_temp(a, &op);
        }
    }
    let msg = ctx.intern_string_literal("value is not a function");
    let raiser = ctx.intrinsics.throw_type_error_str;
    let cur = ctx.cur_block;
    ctx.f
        .append_void(cur, InstKind::Call(raiser, vec![Operand::Value(msg)]));
    ctx.emit_throw_check(None);
}
