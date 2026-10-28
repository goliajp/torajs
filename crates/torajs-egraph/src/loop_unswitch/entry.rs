//! The two edits `apply` makes around the copied loop: folding a branch
//! on the decided condition to the arm it takes, and the block on every
//! way into the loop that decides once.

use crate::id_hash::HashSet;

use torajs_core::ssa::{
    Block, BlockId, Function, Inst, InstKind, Operand, Terminator, Type, ValueId,
};

use super::Plan;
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

/// A new block takes every edge into the loop's header from a block
/// outside the loop (one of the `outside` blocks there were before the
/// copy) and branches to the copy headed by `fast` or to the loop as it
/// was. A width test is already a value there; a
/// flag test is the cell's value at entry, read in the new block.
pub(super) fn decide_on_entry(func: &mut Function, plan: &Plan, fast: BlockId, outside: usize) {
    let (insts, cond, copy_on_then) = match plan.flag {
        None => (Vec::new(), plan.cond, true),
        Some(t) => {
            let at_entry = push_value(&mut func.values, Type::Bool);
            let test = Inst {
                result: Some(at_entry),
                kind: InstKind::ICmp(t.pred, Operand::Value(t.cell), Operand::ConstI64(0)),
                origin: None,
            };
            (vec![test], at_entry, t.fast_then)
        }
    };
    let whole = plan.header;
    let pre = BlockId(func.blocks.len() as u32);
    func.blocks.push(Block {
        id: pre,
        insts,
        term: Terminator::CondBr {
            cond: Operand::Value(cond),
            then_blk: if copy_on_then { fast } else { whole },
            else_blk: if copy_on_then { whole } else { fast },
        },
    });
    let region: HashSet<BlockId> = plan.region.iter().copied().collect();
    for bi in 0..outside {
        if !region.contains(&BlockId(bi as u32)) {
            retarget_edge(&mut func.blocks[bi].term, plan.header, pre);
        }
    }
}
