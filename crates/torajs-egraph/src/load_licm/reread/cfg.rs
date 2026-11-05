//! The control-flow questions `reread` asks: where the loop's
//! preheader is (making one when the loop has several ways in), and
//! which header-word reads may hand their uses the register cell
//! itself rather than a copy of it.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{Block, BlockId, Function, Operand, Terminator, ValueId};

use super::LoadRereadStats;

/// Each block's predecessors, each once, in ascending block order.
pub(super) fn preds(func: &Function) -> Vec<Vec<BlockId>> {
    let mut preds: Vec<Vec<BlockId>> = vec![Vec::new(); func.blocks.len()];
    for (bi, block) in func.blocks.iter().enumerate() {
        let b = BlockId(bi as u32);
        for s in succs(&block.term) {
            let p = &mut preds[s.0 as usize];
            if p.last() != Some(&b) {
                p.push(b);
            }
        }
    }
    preds
}

/// The loop's preheader: its single way in from outside when that is a
/// plain jump, otherwise a new block every outside edge now goes
/// through. `body` is the loop's blocks, sorted by id; `preds` (from
/// [`preds`]) is kept up to date.
pub(super) fn preheader(
    func: &mut Function,
    header: BlockId,
    body: &[BlockId],
    preds: &mut Vec<Vec<BlockId>>,
    stats: &mut LoadRereadStats,
) -> BlockId {
    let (outside, inside): (Vec<BlockId>, Vec<BlockId>) = preds[header.0 as usize]
        .iter()
        .partition(|b| !super::plan::in_body(body, **b));
    if let [p] = outside.as_slice()
        && matches!(func.blocks[p.0 as usize].term, Terminator::Br(_))
    {
        return *p;
    }
    let pre = BlockId(func.blocks.len() as u32);
    func.blocks.push(Block {
        id: pre,
        insts: Vec::new(),
        term: Terminator::Br(header),
    });
    let mut into_header = inside;
    into_header.push(pre);
    preds[header.0 as usize] = into_header;
    preds.push(outside.clone());
    for b in outside {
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
    stats.preheaders_made += 1;
    pre
}

pub(super) fn succs(term: &Terminator) -> impl Iterator<Item = BlockId> + use<> {
    let (a, b) = match term {
        Terminator::Br(t) => (Some(*t), None),
        Terminator::CondBr {
            then_blk, else_blk, ..
        } => (Some(*then_blk), Some(*else_blk)),
        Terminator::Ret(_) | Terminator::Unreachable => (None, None),
    };
    a.into_iter().chain(b)
}

/// Blocks reachable from `from`'s successors without passing through
/// `header` (the next iteration starts there), marked by block id.
fn reach(func: &Function, from: &[BlockId], header: BlockId) -> Vec<bool> {
    let mut seen = vec![false; func.blocks.len()];
    let mut work: Vec<BlockId> = from
        .iter()
        .flat_map(|b| succs(&func.blocks[b.0 as usize].term))
        .collect();
    while let Some(b) = work.pop() {
        if b == header || std::mem::replace(&mut seen[b.0 as usize], true) {
            continue;
        }
        work.extend(succs(&func.blocks[b.0 as usize].term));
    }
    seen
}

/// Per value of `reads`, the block of each of its uses (an
/// instruction's operand or the terminator's), from one walk over the
/// function.
pub(super) fn use_blocks<T>(
    func: &Function,
    reads: &HashMap<ValueId, T>,
) -> HashMap<ValueId, Vec<BlockId>> {
    let mut uses: HashMap<ValueId, Vec<BlockId>> = HashMap::default();
    for (bi, block) in func.blocks.iter().enumerate() {
        let b = BlockId(bi as u32);
        for inst in &block.insts {
            torajs_core::ssa::visit_value_operands(&inst.kind, |v| {
                if reads.contains_key(&v) {
                    uses.entry(v).or_default().push(b);
                }
            });
        }
        if let Terminator::CondBr {
            cond: Operand::Value(v),
            ..
        }
        | Terminator::Ret(Some(Operand::Value(v))) = &block.term
            && reads.contains_key(v)
        {
            uses.entry(*v).or_default().push(b);
        }
    }
    uses
}

/// Of the header-word reads `reads` (result → (block, index)), those
/// whose every use sees the cell holding the value the read would
/// have produced: no re-read (`rereads`: block → indexes of the
/// kernel calls followed by one) lies after the read in its block, or
/// on a path from it to a use within the same iteration. Their uses
/// can name the cell directly; the others keep `r = copy cell`. A read
/// used only in its own block asks no path; the paths are walked once
/// per block the other reads sit in.
pub(super) fn direct_reads(
    func: &Function,
    header: BlockId,
    reads: &HashMap<ValueId, (BlockId, usize)>,
    rereads: &HashMap<BlockId, Vec<usize>>,
    uses: &HashMap<ValueId, Vec<BlockId>>,
) -> HashSet<ValueId> {
    let kernel_blocks: Vec<BlockId> = rereads.keys().copied().collect();
    let mut tainted_from: HashMap<BlockId, Vec<bool>> = HashMap::default();
    let mut direct = HashSet::default();
    for (r, (d, i)) in reads {
        if rereads.get(d).is_some_and(|ks| ks.iter().any(|k| k > i)) {
            continue;
        }
        let us = uses.get(r).map_or(&[][..], Vec::as_slice);
        if us.iter().any(|u| u != d) {
            let tainted = tainted_from.entry(*d).or_insert_with(|| {
                let after_def = reach(func, &[*d], header);
                let hit: Vec<BlockId> = kernel_blocks
                    .iter()
                    .copied()
                    .filter(|k| after_def[k.0 as usize])
                    .collect();
                let mut tainted = reach(func, &hit, header);
                for k in hit {
                    tainted[k.0 as usize] = true;
                }
                tainted
            });
            if us.iter().any(|u| u != d && tainted[u.0 as usize]) {
                continue;
            }
        }
        direct.insert(*r);
    }
    direct
}
