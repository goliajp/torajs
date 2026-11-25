//! How one step of the predicate walk leaves: the hit writes the
//! result and ends the walk, the miss steps on; the hold on the element
//! the predicate saw ends where the element is last read.

use crate::ssa::{BlockId, IPred, InstKind, Operand, Terminator, Type, ValueId};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower::call_hold::Holds;

/// Where one step of the walk leaves for: the hit writes the result
/// and ends the walk, the miss steps on.
pub(super) struct Exit<'m> {
    pub(super) method: &'m str,
    pub(super) elem: ValueId,
    pub(super) elem_ty: Type,
    pub(super) i_now: ValueId,
    pub(super) result_slot: ValueId,
    pub(super) after_blk: BlockId,
    pub(super) next_blk: BlockId,
}

/// Branches on the predicate's answer `pred_op` to the hit and the
/// miss, ending the hold on the element where it is last read: right
/// away, but for `find` / `findLast`, whose hit hands the element out
/// and so ends it on the hit and on the miss apart.
pub(super) fn emit_exits(
    ctx: &mut LowerCtx<'_>,
    exit: &Exit<'_>,
    pred_op: Operand,
    mut hold: Holds,
) {
    let method = exit.method;
    // only a held element needs the miss leg of its own
    let held = if (method == "find" || method == "findLast") && !hold.is_empty() {
        hold.settle(ctx);
        Some(hold)
    } else {
        hold.release(ctx);
        None
    };
    let break_cond = break_cond(ctx, method, pred_op);
    let hit_blk = ctx.f.add_block();
    let miss_blk = if held.is_some() {
        ctx.f.add_block()
    } else {
        exit.next_blk
    };
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond: break_cond,
            then_blk: hit_blk,
            else_blk: miss_blk,
        },
    );
    emit_hit(ctx, exit, hit_blk, held.as_ref());
    if let Some(h) = &held {
        ctx.cur_block = miss_blk;
        h.end_path(ctx);
        ctx.f.set_term(ctx.cur_block, Terminator::Br(exit.next_blk));
    }
}

/// some + findIndex break on `pred == true`; every breaks on
/// `pred == false`.
fn break_cond(ctx: &mut LowerCtx<'_>, method: &str, pred_op: Operand) -> Operand {
    if method == "every" {
        let inv = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::ICmp(IPred::Eq, pred_op, Operand::ConstBool(false)),
            Type::Bool,
            None,
        );
        Operand::Value(inv)
    } else {
        pred_op
    }
}

/// The hit writes the method's result and leaves the walk. For find /
/// findLast the element is the result; a refcounted element takes its
/// own +1 so the caller's binding does not share the source's slot.
fn emit_hit(ctx: &mut LowerCtx<'_>, exit: &Exit<'_>, hit_blk: BlockId, held: Option<&Holds>) {
    ctx.cur_block = hit_blk;
    let hit_val = hit_value(ctx, exit.method, exit.elem, exit.elem_ty, exit.i_now);
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(hit_val, Operand::Value(exit.result_slot), 0),
    );
    if let Some(h) = held {
        h.end_path(ctx);
    }
    ctx.f
        .set_term(ctx.cur_block, Terminator::Br(exit.after_blk));
}

/// The value a hit writes to the result slot, per method: the index,
/// a bool, or the element itself — a refcounted element taking its
/// own +1, a bool boxed, and a substring VIEW copied out as an owned
/// string (a view does not leave its split block).
fn hit_value(
    ctx: &mut LowerCtx<'_>,
    method: &str,
    elem: ValueId,
    elem_ty: Type,
    i_now2: ValueId,
) -> Operand {
    match method {
        "findIndex" | "findLastIndex" => Operand::Value(i_now2),
        "some" => Operand::ConstBool(true),
        "every" => Operand::ConstBool(false),
        "find" | "findLast" => {
            // A found VIEW leaves its split block as an owned copy;
            // the result slot is typed Str for it.
            if elem_ty == Type::Substr {
                let owned = ctx.f.append_inst(
                    ctx.cur_block,
                    InstKind::Call(ctx.intrinsics.substr_to_owned, vec![Operand::Value(elem)]),
                    Type::Str,
                    None,
                );
                Operand::Value(owned)
            } else {
                if elem_ty.is_refcounted() {
                    ctx.emit_rc_inc(Operand::Value(elem));
                }
                if elem_ty == Type::Bool {
                    ctx.box_to_any(Operand::Value(elem))
                } else {
                    Operand::Value(elem)
                }
            }
        }
        _ => unreachable!(),
    }
}
