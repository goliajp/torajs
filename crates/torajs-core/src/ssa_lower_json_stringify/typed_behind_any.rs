//! An `any[]` value whose block may still be a typed one.
//!
//! A typed array shared into an `Arr<Any>` slot keeps its raw-slot
//! layout and carries its element kind on the header instead. The
//! static unfold reads every slot as a NaN-box, which is right only for
//! a block that is `FLAG_ARR_ANY` itself; any other block goes to the
//! runtime walk, which reads each slot by the recorded kind.

use crate::ssa::{ArrId, BinOp, HEADER_WORD_ARR_ANY, IPred, InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;

/// `[<e0>,...]` for an `Arr<Any>` value: the unfold over a
/// `FLAG_ARR_ANY` block, the runtime walk over any other.
pub(super) fn lower_any_arr(
    ctx: &mut LowerCtx,
    val_op: Operand,
    arr_id: ArrId,
    fe_elem: Option<crate::check::Type>,
    gap: Option<Operand>,
    depth: u32,
) -> Operand {
    super::composite::with_null_gate(ctx, &val_op.clone(), "__json_arr_out", |ctx| {
        let out = ctx.alloca_in_entry(Type::Str, Some("__json_any_arr"));
        let word = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::Load(Type::I64, val_op, 0),
            Type::I64,
            None,
        );
        let flag = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::BinOp(
                BinOp::And,
                Operand::Value(word),
                Operand::ConstI64(HEADER_WORD_ARR_ANY),
            ),
            Type::I64,
            None,
        );
        let is_any = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::ICmp(IPred::Ne, Operand::Value(flag), Operand::ConstI64(0)),
            Type::Bool,
            None,
        );
        let unfold_blk = ctx.f.add_block();
        let walk_blk = ctx.f.add_block();
        let done_blk = ctx.f.add_block();
        ctx.f.set_term(
            ctx.cur_block,
            Terminator::CondBr {
                cond: Operand::Value(is_any),
                then_blk: unfold_blk,
                else_blk: walk_blk,
            },
        );
        ctx.cur_block = unfold_blk;
        let unfolded = super::composite::lower_arr_walk(ctx, val_op, arr_id, fe_elem, gap, depth);
        store_and_join(ctx, unfolded, out, done_blk);

        ctx.cur_block = walk_blk;
        // the box is an rc-neutral encode of the borrowed array
        let boxed = ctx.box_to_any(val_op);
        let walked = super::emit_any_walk(ctx, boxed, gap, depth);
        ctx.emit_throw_check(None);
        store_and_join(ctx, walked, out, done_blk);

        ctx.cur_block = done_blk;
        let v = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::Load(Type::Str, Operand::Value(out), 0),
            Type::Str,
            None,
        );
        Operand::Value(v)
    })
}

fn store_and_join(
    ctx: &mut LowerCtx,
    v: Operand,
    out: crate::ssa::ValueId,
    done_blk: crate::ssa::BlockId,
) {
    ctx.f
        .append_void(ctx.cur_block, InstKind::Store(v, Operand::Value(out), 0));
    ctx.f.set_term(ctx.cur_block, Terminator::Br(done_blk));
}
