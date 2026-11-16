//! Reporting a capture box to the cycle collector from a synthesized
//! trace: a closure env's (`ssa_lower_env_trace`) and a suspended async
//! frame's (the e-graph's suspend split).
//!
//! What a holder keeps is the box's value-word pointer, the one
//! compiled code reads and writes through; the collector wants the box,
//! whose header sits [`VALUE_OFF`] below it (`torajs_abi::capture_box`).

use super::{BinOp, BlockId, Function, IPred, InstKind, Operand, Terminator, Type, ValueId};

/// How far a capture box's value word sits past its header.
pub const VALUE_OFF: i64 = torajs_abi::capture_box::VALUE_OFF as i64;

/// Branch on the value-word pointer `word` at the end of block `b`: a
/// null word (no box, or an edge the collector cut) reports nothing. On
/// a box, answers the block to report it in, the box's header pointer
/// there, and the block both paths join at; the caller ends the report
/// block with a branch to the join.
pub fn on_box(f: &mut Function, b: BlockId, word: ValueId) -> (BlockId, ValueId, BlockId) {
    let report = f.add_block();
    let join = f.add_block();
    let held = InstKind::ICmp(IPred::Ne, Operand::Value(word), Operand::ConstPtrNull);
    let held = f.append_inst(b, held, Type::Bool, None);
    f.set_term(
        b,
        Terminator::CondBr {
            cond: Operand::Value(held),
            then_blk: report,
            else_blk: join,
        },
    );
    let w = f.append_inst(
        report,
        InstKind::PtrToInt(Operand::Value(word)),
        Type::I64,
        None,
    );
    let base = InstKind::BinOp(BinOp::Sub, Operand::Value(w), Operand::ConstI64(VALUE_OFF));
    let base = f.append_inst(report, base, Type::I64, None);
    let base = f.append_inst(
        report,
        InstKind::IntToPtr(Operand::Value(base)),
        Type::Ptr,
        None,
    );
    (report, base, join)
}
