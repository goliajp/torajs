//! The block order a tag-first rewrite leaves.

use torajs_core::ssa::{Block, BlockId, Function, Terminator};

/// Moves each list of blocks, in its order, to just before its block.
/// Layout keeps the lower-placed of two arms it cannot rank in front:
/// the double arm's copy goes in front of the flag test, which falls
/// through into the int arm, in front of the double arm the flag test
/// reaches. Every block moved and every one it moves in front of is
/// one the install made.
pub(super) fn place(func: &mut Function, moves: &[(Vec<u32>, u32)]) {
    let mut order: Vec<u32> = (0..func.blocks.len() as u32).collect();
    for (moved, before) in moves {
        order.retain(|b| !moved.contains(b));
        let at = order
            .iter()
            .position(|b| b == before)
            .expect("a placed block");
        order.splice(at..at, moved.iter().copied());
    }
    let mut remap = vec![0u32; order.len()];
    for (new, &old) in order.iter().enumerate() {
        remap[old as usize] = new as u32;
    }
    let mut by_id: Vec<Option<Block>> = func.blocks.drain(..).map(Some).collect();
    for &old in &order {
        let mut block = by_id[old as usize].take().expect("each block once");
        block.id = BlockId(remap[old as usize]);
        match &mut block.term {
            Terminator::Br(t) => t.0 = remap[t.0 as usize],
            Terminator::CondBr {
                then_blk, else_blk, ..
            } => {
                then_blk.0 = remap[then_blk.0 as usize];
                else_blk.0 = remap[else_blk.0 as usize];
            }
            Terminator::Ret(_) | Terminator::Unreachable => {}
        }
        func.blocks.push(block);
    }
}
