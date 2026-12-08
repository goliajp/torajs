//! The frame's trace, per suspension point: the words a point keeps
//! (`trace`) added to the trace the lowering built.
//!
//! That trace (built by the lowering with the links and the parameter
//! words) then reads the state and, for each point that keeps any
//! word, visits those words with index `TRACE_STATE_WORD | word`.

use torajs_core::ssa::capture_box;
use torajs_core::ssa::suspend::{FRAME_STATE_OFF, TRACE_STATE_WORD};
use torajs_core::ssa::{
    BinOp, BlockId, Function, IndirectTag, InstKind, Operand, SigId, Terminator, Type,
};

use super::cut::fresh_block;
use super::trace::Word;

/// Add the points' words to `trace`, whose entry block reports the
/// links and the parameter words and returns.
pub(super) fn add_points(trace: &mut Function, words: &[Vec<Word>], visit_sig: SigId) {
    if words.iter().all(Vec::is_empty) {
        return;
    }
    let [frame, visit, ctx] = trace.params[..] else {
        unreachable!("a frame trace takes (frame, visit, ctx)")
    };
    let entry = BlockId(0);
    let exit = fresh_block(trace);
    trace.blocks[exit.0 as usize].term = Terminator::Ret(None);
    let state = trace.append_inst(
        entry,
        InstKind::Load(Type::I64, Operand::Value(frame), FRAME_STATE_OFF),
        Type::I64,
        None,
    );
    let mut targets: Vec<(i64, BlockId)> = Vec::new();
    for (k, offs) in words.iter().enumerate() {
        if offs.is_empty() {
            continue;
        }
        let first = fresh_block(trace);
        let mut b = first;
        for &(off, is_box) in offs {
            let base = trace.append_inst(
                b,
                InstKind::PtrToInt(Operand::Value(frame)),
                Type::I64,
                None,
            );
            let sum = InstKind::BinOp(
                BinOp::Add,
                Operand::Value(base),
                Operand::ConstI64(off as i64),
            );
            let sum = trace.append_inst(b, sum, Type::I64, None);
            let addr =
                trace.append_inst(b, InstKind::IntToPtr(Operand::Value(sum)), Type::Ptr, None);
            let load = InstKind::Load(Type::Ptr, Operand::Value(frame), off);
            let child = trace.append_inst(b, load, Type::Ptr, None);
            let (at, child, join) = if is_box {
                capture_box::on_box(trace, b, child)
            } else {
                (b, child, b)
            };
            let idx = Operand::ConstI64(TRACE_STATE_WORD | (off / 8) as i64);
            let args = vec![
                idx,
                Operand::Value(child),
                Operand::Value(addr),
                Operand::Value(ctx),
            ];
            trace.append_void(
                at,
                InstKind::CallIndirect(
                    IndirectTag::post_settle(),
                    visit_sig,
                    Operand::Value(visit),
                    args,
                ),
            );
            if at != join {
                trace.blocks[at.0 as usize].term = Terminator::Br(join);
                b = join;
            }
        }
        trace.blocks[b.0 as usize].term = Terminator::Br(exit);
        targets.push((k as i64 + 1, first));
    }
    let state = Operand::Value(state);
    super::branch::on_state(trace, entry, state, &targets, Some(exit));
}
