//! The test the outer walk of `flatMap` makes before it maps an index.

use crate::ssa::{BlockId, InstKind, Operand, Terminator, Type, ValueId};
use crate::ssa_lower::LowerCtx;

/// §23.1.3.13.1 step 3.b — FlattenIntoArray asks HasProperty before
/// it reads an index, so a hole is not mapped. The header test runs per
/// step (a callback can make holes, and each step already calls it and
/// pushes); only a cell that can have holes asks `arr_has_index`, and
/// an absent index steps straight to the next. A source that may get
/// shorter (`shrink`, `source_change`) also tests the index against
/// its length now on the dense path.
pub(super) fn emit_outer_present_gate(
    ctx: &mut LowerCtx<'_>,
    src_arr: ValueId,
    i_now: ValueId,
    i_slot: ValueId,
    oh: BlockId,
    shrink: bool,
) {
    let holey = ctx.emit_hof_sparse_probe(src_arr);
    let ask_blk = ctx.f.add_block();
    let skip_blk = ctx.f.add_block();
    let visit_blk = ctx.f.add_block();
    let dense_blk = if shrink { ctx.f.add_block() } else { visit_blk };
    let cur = ctx.cur_block;
    ctx.f.set_term(
        cur,
        Terminator::CondBr {
            cond: Operand::Value(holey),
            then_blk: ask_blk,
            else_blk: dense_blk,
        },
    );
    if shrink {
        ctx.cur_block = dense_blk;
        ctx.emit_hof_len_gate(src_arr, i_now, skip_blk);
        let cur = ctx.cur_block;
        ctx.f.set_term(cur, Terminator::Br(visit_blk));
    }
    ctx.cur_block = ask_blk;
    ctx.emit_hof_typed_gate(
        crate::ssa_lower_arr_hole_gate::TypedGate::Present,
        src_arr,
        i_now,
        skip_blk,
    );
    let cur = ctx.cur_block;
    ctx.f.set_term(cur, Terminator::Br(visit_blk));
    emit_skip_step(ctx, skip_blk, i_now, i_slot, oh);
    ctx.cur_block = visit_blk;
}

/// The skip leg: an absent index steps the cursor and goes back to the
/// header `oh`.
fn emit_skip_step(
    ctx: &mut LowerCtx<'_>,
    skip_blk: BlockId,
    i_now: ValueId,
    i_slot: ValueId,
    oh: BlockId,
) {
    let i_next = ctx.f.append_inst(
        skip_blk,
        InstKind::BinOp(
            crate::ssa::BinOp::Add,
            Operand::Value(i_now),
            Operand::ConstI64(1),
        ),
        Type::I64,
        None,
    );
    ctx.f.append_void(
        skip_blk,
        InstKind::Store(Operand::Value(i_next), Operand::Value(i_slot), 0),
    );
    ctx.f.set_term(skip_blk, Terminator::Br(oh));
}
