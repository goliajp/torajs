//! The edits `apply` makes around the loop as it was: folding its
//! branches on a decided width test in place, and the blocks on every
//! way into the loop that decide once which loop runs.

use torajs_core::ssa::{
    Block, BlockId, Function, Inst, InstKind, Operand, Terminator, Type, ValueId,
};

use super::flag_cell::FlagTest;
use crate::float_demote::cfg::retarget_edge;
use crate::float_demote::push_value;

/// `block`'s branch on `cond`, if it has one, becomes a jump to the arm
/// `taken` names.
pub(super) fn fold(func: &mut Function, block: BlockId, cond: ValueId, taken: bool) {
    let block = &mut func.blocks[block.0 as usize];
    if let Terminator::CondBr {
        cond: Operand::Value(c),
        then_blk,
        else_blk,
    } = block.term
        && c == cond
    {
        block.term = Terminator::Br(if taken { then_blk } else { else_blk });
    }
}

/// Which loop a run entering `whole` takes: the flag tests in turn,
/// each on its cell's value at entry, send a run with the bits set to
/// the loop as it was; a run past all of them reaches `fast`, or the
/// width test choosing between the two copies `width` names (`then`
/// for a true test). The first deciding block takes every edge into
/// `whole` from a block outside the loop (one of the `outside` blocks
/// there were before the copies).
pub(super) fn decide_on_entry(
    func: &mut Function,
    whole: BlockId,
    in_region: &[bool],
    outside: usize,
    flags: &[FlagTest],
    width: Option<(ValueId, BlockId, BlockId)>,
    fast: BlockId,
) {
    let mut next = match width {
        Some((w, then_blk, else_blk)) => push_block(
            func,
            Vec::new(),
            Terminator::CondBr {
                cond: Operand::Value(w),
                then_blk,
                else_blk,
            },
        ),
        None => fast,
    };
    for t in flags.iter().rev() {
        let at_entry = push_value(&mut func.values, Type::Bool);
        let test = Inst {
            result: Some(at_entry),
            kind: InstKind::ICmp(t.pred, Operand::Value(t.cell), Operand::ConstI64(0)),
            origin: None,
        };
        let (then_blk, else_blk) = if t.fast_then {
            (next, whole)
        } else {
            (whole, next)
        };
        next = push_block(
            func,
            vec![test],
            Terminator::CondBr {
                cond: Operand::Value(at_entry),
                then_blk,
                else_blk,
            },
        );
    }
    // blocks an earlier loop's copies added are outside this one
    for bi in 0..outside {
        if !in_region.get(bi).copied().unwrap_or(false) {
            retarget_edge(&mut func.blocks[bi].term, whole, next);
        }
    }
}

fn push_block(func: &mut Function, insts: Vec<Inst>, term: Terminator) -> BlockId {
    let id = BlockId(func.blocks.len() as u32);
    func.blocks.push(Block { id, insts, term });
    id
}
