//! A copy of a loop built with its decided branches already folded:
//! only the blocks a run entering at the header can reach under those
//! decisions are copied, so the arms the copy never takes are not made
//! and then swept, and a test only the folded branches read is not
//! copied at all.

use crate::id_hash::HashMap;

use torajs_core::ssa::{
    Block, BlockId, Function, Operand, Terminator, ValueId, rewrite_value_operands,
    visit_value_operands,
};

use super::defs::Defs;
use crate::float_demote::cfg::successors;
use crate::float_demote::push_value;

/// A decided branch condition and the arm it takes: `then` when true.
pub(super) type Fold = (ValueId, bool);

/// The arm a branch on a decided condition takes.
fn taken(term: &Terminator, folds: &[Fold]) -> Option<BlockId> {
    let Terminator::CondBr {
        cond: Operand::Value(c),
        then_blk,
        else_blk,
    } = *term
    else {
        return None;
    };
    let (_, then) = folds.iter().find(|(f, _)| *f == c)?;
    Some(if *then { then_blk } else { else_blk })
}

/// The blocks of the region a run entering at `header` reaches when
/// every decided branch takes its arm, in region order.
pub(super) fn reach(
    func: &Function,
    in_region: &[bool],
    region: &[BlockId],
    header: BlockId,
    folds: &[Fold],
) -> Vec<BlockId> {
    let mut seen = vec![false; func.blocks.len()];
    let mut stack = vec![header];
    while let Some(b) = stack.pop() {
        // an exit may lead to a block an earlier loop's copies added
        let inside = in_region.get(b.0 as usize).copied().unwrap_or(false);
        if !inside || std::mem::replace(&mut seen[b.0 as usize], true) {
            continue;
        }
        let term = &func.blocks[b.0 as usize].term;
        match taken(term, folds) {
            Some(arm) => stack.push(arm),
            None => stack.extend(successors(term)),
        }
    }
    region
        .iter()
        .copied()
        .filter(|b| seen[b.0 as usize])
        .collect()
}

/// The decided conditions defined in `blocks` that nothing there reads
/// but a folded branch: the copy leaves their definition out.
pub(super) fn unread_folds(func: &Function, blocks: &[BlockId], folds: &[Fold]) -> Vec<ValueId> {
    let mut read = vec![false; folds.len()];
    let mut defined = vec![false; folds.len()];
    let mark = |flags: &mut [bool], v: ValueId| {
        if let Some(i) = folds.iter().position(|(f, _)| *f == v) {
            flags[i] = true;
        }
    };
    for b in blocks {
        let block = &func.blocks[b.0 as usize];
        for inst in &block.insts {
            visit_value_operands(&inst.kind, |v| mark(&mut read, v));
            if let Some(r) = inst.result {
                mark(&mut defined, r);
            }
        }
        if taken(&block.term, folds).is_none()
            && let Terminator::CondBr {
                cond: Operand::Value(c),
                ..
            } = block.term
        {
            mark(&mut read, c);
        }
    }
    folds
        .iter()
        .enumerate()
        .filter(|(i, _)| defined[*i] && !read[*i])
        .map(|(_, (f, _))| *f)
        .collect()
}

/// Appends a copy of `blocks` (a region's blocks `reach` kept for
/// `folds`) with every decided branch a jump; nothing enters it yet.
/// The loop's cells keep their ids, so whichever loop ran, the code
/// after it reads what that one left; every other value the copy
/// defines gets a fresh id. Returns the copy of `header`.
pub(super) fn clone_folded(
    func: &mut Function,
    defs: &Defs,
    blocks: &[BlockId],
    header: BlockId,
    folds: &[Fold],
) -> BlockId {
    let dropped = unread_folds(func, blocks, folds);
    let base = func.blocks.len() as u32;
    let bmap: HashMap<BlockId, BlockId> = blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (*b, BlockId(base + i as u32)))
        .collect();
    let mut vmap: HashMap<ValueId, ValueId> = HashMap::default();
    for b in blocks {
        for i in 0..func.blocks[b.0 as usize].insts.len() {
            let Some(r) = func.blocks[b.0 as usize].insts[i].result else {
                continue;
            };
            if !defs.is_cell(r) && !dropped.contains(&r) {
                let ty = func.values[r.0 as usize].ty;
                vmap.insert(r, push_value(&mut func.values, ty));
            }
        }
    }
    let value = |v: ValueId| vmap.get(&v).copied().unwrap_or(v);
    let block_of = |b: BlockId| bmap.get(&b).copied().unwrap_or(b);
    for b in blocks {
        let src = &func.blocks[b.0 as usize];
        let insts = src
            .insts
            .iter()
            .filter(|i| !i.result.is_some_and(|r| dropped.contains(&r)))
            .map(|i| {
                let mut inst = i.clone();
                inst.result = inst.result.map(value);
                rewrite_value_operands(&mut inst.kind, value);
                inst
            })
            .collect();
        let term = match (taken(&src.term, folds), &src.term) {
            (Some(arm), _) => Terminator::Br(block_of(arm)),
            (None, Terminator::Br(t)) => Terminator::Br(block_of(*t)),
            (
                None,
                Terminator::CondBr {
                    cond,
                    then_blk,
                    else_blk,
                },
            ) => Terminator::CondBr {
                cond: map_operand(*cond, value),
                then_blk: block_of(*then_blk),
                else_blk: block_of(*else_blk),
            },
            (None, Terminator::Ret(op)) => Terminator::Ret(op.map(|o| map_operand(o, value))),
            (None, other) => other.clone(),
        };
        func.blocks.push(Block {
            id: bmap[b],
            insts,
            term,
        });
    }
    bmap[&header]
}

fn map_operand(op: Operand, value: impl Fn(ValueId) -> ValueId) -> Operand {
    match op {
        Operand::Value(v) => Operand::Value(value(v)),
        other => other,
    }
}
