//! The loop's step and the after block's product, for the
//! [`super`] callback-method lowering.

use super::LoopFrame;
use crate::ssa::{BinOp as SsaBinOp, InstKind, Operand, Terminator, Type, ValueId};
use crate::ssa_lower::LowerCtx;

/// Step (`i = i ± 1`, Br back to header) + after-block produce
/// (`map`/`filter` → dst load; `reduce`/`reduceRight` → acc load;
/// `forEach` → ConstI64(0)). S132 — reduceRight decrements; others
/// increment.
pub(crate) fn end_loop_and_produce(
    ctx: &mut LowerCtx<'_>,
    frame: LoopFrame,
    method: &str,
    dst_slot: Option<ValueId>,
    acc_slot: Option<ValueId>,
    dst_arr_ty: Type,
    acc_ty: Type,
) -> Operand {
    let cur = ctx.cur_block;
    ctx.f.set_term(cur, Terminator::Br(frame.step_blk));
    ctx.cur_block = frame.step_blk;
    // The exotic arm's owned element read is spent here, after the
    // visit — the body's consumers keep their borrow contract.
    if let (Some(os), Some(of)) = (frame.owned_slot, frame.owned_flag) {
        ctx.emit_hof_release_owned(os, of);
    }
    let i_then = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::I64, Operand::Value(frame.i_slot), 0),
        Type::I64,
        None,
    );
    let step_op = if method == "reduceRight" {
        SsaBinOp::Sub
    } else {
        SsaBinOp::Add
    };
    let i_next = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::BinOp(step_op, Operand::Value(i_then), Operand::ConstI64(1)),
        Type::I64,
        None,
    );
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(Operand::Value(i_next), Operand::Value(frame.i_slot), 0),
    );
    ctx.f
        .set_term(ctx.cur_block, Terminator::Br(frame.header_blk));
    ctx.cur_block = frame.after_blk;
    match method {
        "map" | "filter" => {
            // The running length has been in a register since the
            // preheader; settle the cell's word before anyone reads it.
            if let Some(state) = frame.dst_fast {
                ctx.emit_prereserved_len_writeback(state);
            }
            let v = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::Load(dst_arr_ty, Operand::Value(dst_slot.unwrap()), 0),
                dst_arr_ty,
                None,
            );
            Operand::Value(v)
        }
        "reduce" | "reduceRight" => {
            let v = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::Load(acc_ty, Operand::Value(acc_slot.unwrap()), 0),
                acc_ty,
                None,
            );
            Operand::Value(v)
        }
        "forEach" => Operand::ConstI64(0),
        _ => unreachable!(),
    }
}
