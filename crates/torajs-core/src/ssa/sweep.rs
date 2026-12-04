//! Dropping the blocks the entry no longer reaches.

use super::{BlockId, Function, Terminator};

/// Drop blocks no longer reachable from the entry block and renumber
/// the survivors (the `BlockId.0 == position` invariant the whole
/// pipeline relies on). Answers `None` when every block is reachable
/// and nothing changed; otherwise each old block's new number, with
/// `u32::MAX` for a dropped block.
///
/// Sound as a plain terminator remap because the IR has no phi nodes:
/// a removed block's id appears only in `Terminator`s, all of which
/// are rewritten here.
pub fn sweep_unreachable_blocks(func: &mut Function) -> Option<Vec<u32>> {
    let n = func.blocks.len();
    let mut reachable = vec![false; n];
    let mut stack = vec![0usize];
    while let Some(b) = stack.pop() {
        if reachable[b] {
            continue;
        }
        reachable[b] = true;
        match &func.blocks[b].term {
            Terminator::Br(t) => stack.push(t.0 as usize),
            Terminator::CondBr {
                then_blk, else_blk, ..
            } => {
                stack.push(then_blk.0 as usize);
                stack.push(else_blk.0 as usize);
            }
            Terminator::Ret(_) | Terminator::Unreachable => {}
        }
    }
    if reachable.iter().all(|r| *r) {
        return None;
    }
    let mut remap = vec![u32::MAX; n]; // new id by old id, which is the position
    let mut next = 0u32;
    for (i, r) in reachable.iter().enumerate() {
        if *r {
            remap[func.blocks[i].id.0 as usize] = next;
            next += 1;
        }
    }
    let mut i = 0usize;
    func.blocks.retain(|_| {
        let keep = reachable[i];
        i += 1;
        keep
    });
    for block in func.blocks.iter_mut() {
        block.id = BlockId(remap[block.id.0 as usize]);
        match &mut block.term {
            Terminator::Br(t) => t.0 = remap[t.0 as usize],
            Terminator::CondBr {
                then_blk, else_blk, ..
            } => {
                then_blk.0 = remap[then_blk.0 as usize];
                else_blk.0 = remap[else_blk.0 as usize];
            }
            _ => {}
        }
    }
    Some(remap)
}
