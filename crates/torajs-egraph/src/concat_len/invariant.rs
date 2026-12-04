//! A measured concat whose operands the loop around it never changes.
//!
//! A Str or view cell is immutable, so the lengths of two operands
//! defined before the loop are the same on every iteration: the null
//! tests, the loads, the sum and the bound test are made once, on the
//! loop's single way in (a new block when there is no plain jump in),
//! and the loop branches on the one flag they leave. Every def of an operand must lie outside the loop (a cell
//! the paths into the loop set is as good as one def), and nothing in
//! the loop may do more than read it (a load, a compare, a
//! reference increment or a borrowing concat): a drop or an append in
//! the loop could end or change the cell. The tests run once per entry
//! into the loop; an entry that runs no iteration pays them for
//! nothing, and loads only after the null tests, so never a NULL.

use crate::cfg_edit::new_block;
use crate::float_demote::cfg::successors;
use crate::id_hash::HashMap;
use crate::str_append::kernels::Kernels;

use torajs_core::ssa::dominator::DominatorTree;
use torajs_core::ssa::loop_analysis::LoopAnalysis;
use torajs_core::ssa::{
    BlockId, Function, Inst, InstKind, Operand, Terminator, ValueId, visit_value_operands,
};

use super::diamond::Side;

/// The block every entry into the innermost loop around `head` comes
/// from, when the operands the diamond would load are the same on
/// every iteration of it; made (and answered with `true`) when the loop
/// has no single plain jump in.
pub(super) fn preheader(
    func: &mut Function,
    kernels: &Kernels,
    head: BlockId,
    sides: [Side; 2],
) -> Option<(BlockId, bool)> {
    let read: Vec<ValueId> = sides
        .iter()
        .filter(|side| side.fact.len.is_none())
        .map(|side| match side.op {
            Operand::Value(x) => Some(x),
            _ => None,
        })
        .collect::<Option<_>>()?;
    if read.is_empty() {
        return None;
    }
    let dom = DominatorTree::compute(func);
    let loops = LoopAnalysis::compute(func, &dom);
    let lp = loops
        .loops()
        .iter()
        .filter(|lp| lp.contains(&head))
        .min_by_key(|lp| lp.body.len())?;
    let mut def_blocks: HashMap<ValueId, Vec<BlockId>> = HashMap::default();
    for block in &func.blocks {
        for inst in &block.insts {
            if let Some(r) = inst.result.filter(|r| read.contains(r)) {
                def_blocks.entry(r).or_default().push(block.id);
            }
        }
    }
    let outside = |x: &ValueId| {
        def_blocks
            .get(x)
            .is_some_and(|defs| defs.iter().all(|b| !lp.contains(b)))
    };
    if !read.iter().all(outside) {
        return None;
    }
    let only_read = lp
        .body
        .iter()
        .flat_map(|b| &func.blocks[b.0 as usize].insts)
        .all(|inst| !names_any(inst, &read) || reads_only(inst, kernels));
    if !only_read {
        return None;
    }
    let header = lp.header;
    let ways_in: Vec<BlockId> = func
        .blocks
        .iter()
        .filter(|b| !lp.contains(&b.id) && successors(&b.term).any(|s| s == header))
        .map(|b| b.id)
        .collect();
    match ways_in.as_slice() {
        [] => None,
        [p] if func.blocks[p.0 as usize].term == Terminator::Br(header) => Some((*p, false)),
        _ => Some((made_preheader(func, header, &ways_in), true)),
    }
}

/// A new block every way in from outside the loop now jumps through.
fn made_preheader(func: &mut Function, header: BlockId, ways_in: &[BlockId]) -> BlockId {
    let pre = new_block(func);
    func.blocks[pre.0 as usize].term = Terminator::Br(header);
    for b in ways_in {
        match &mut func.blocks[b.0 as usize].term {
            Terminator::Br(t) => *t = pre,
            Terminator::CondBr {
                then_blk, else_blk, ..
            } => {
                for t in [then_blk, else_blk] {
                    if *t == header {
                        *t = pre;
                    }
                }
            }
            Terminator::Ret(_) | Terminator::Unreachable => {}
        }
    }
    pre
}

fn names_any(inst: &Inst, values: &[ValueId]) -> bool {
    let mut names = false;
    visit_value_operands(&inst.kind, |v| names |= values.contains(&v));
    names
}

/// An instruction that reads a cell without ending or changing it.
fn reads_only(inst: &Inst, kernels: &Kernels) -> bool {
    match &inst.kind {
        InstKind::Load(..)
        | InstKind::LoadU8Dyn(..)
        | InstKind::LoadU16Dyn(..)
        | InstKind::ICmp(..)
        | InstKind::RcInc(_) => true,
        InstKind::Call(f, _) => kernels.borrowing().any(|k| k == f.fid()),
        _ => false,
    }
}
