//! Copy capture box releases inside a loop, opened inline.
//!
//! Lowering releases a capture box known to hold a Copy payload
//! through a call to `__torajs_capture_box_release_copy`: a null test,
//! the count's decrement and, on zero, the sized free of the 16-byte
//! block. Where such a call sits in a loop, here it becomes that
//! sequence itself (`torajs_core::ssa::capture_box::release_copy_inline`),
//! whose free codegen opens as a push onto the thread cache's row; a
//! call anywhere else stays a call, one instruction instead of the
//! sequence's bytes.
//!
//! After the inliner, so a release a callee's exit brought into its
//! caller's loop counts as in that loop; before the suspend split, so
//! an async body's loops are still whole. A loop is a natural loop of
//! the dominator tree: a block of an irreducible cycle (the dispatch of
//! a generator's state machine entering a loop in its middle) has depth
//! 0 and keeps the call.
//!
//! `TORAJS_COPY_BOX_RELEASE_OFF=1` skips, `TORAJS_COPY_BOX_RELEASE_STATS=1`
//! counts.

use torajs_core::ssa::capture_box::release_copy_inline;
use torajs_core::ssa::dominator::DominatorTree;
use torajs_core::ssa::loop_analysis::LoopAnalysis;
use torajs_core::ssa::{
    BlockId, CallTarget, FuncId, Function, InstKind, Module, Operand, Terminator,
};

const ENTRY: &str = "__torajs_capture_box_release_copy";
const FREE: &str = "__torajs_obj_drop_sized";

#[derive(Debug, Default)]
pub struct CopyBoxReleaseStats {
    /// Calls opened inline, in a loop.
    pub opened: u32,
    /// Calls left as calls, outside every loop.
    pub kept: u32,
}

pub fn open_loop_releases(module: &mut Module) -> CopyBoxReleaseStats {
    let mut stats = CopyBoxReleaseStats::default();
    let Some(entry) = crate::func_ids::find(module, ENTRY) else {
        return stats;
    };
    let Some(free) = crate::func_ids::find(module, FREE) else {
        return stats;
    };
    for func in module.funcs.iter_mut() {
        if !func.is_declaration() {
            open_in_function(func, entry, free, &mut stats);
        }
    }
    stats
}

fn open_in_function(
    func: &mut Function,
    entry: FuncId,
    free: FuncId,
    stats: &mut CopyBoxReleaseStats,
) {
    let sites: Vec<(BlockId, usize)> = func
        .blocks
        .iter()
        .flat_map(|b| {
            b.insts
                .iter()
                .enumerate()
                .filter(|(_, i)| matches!(&i.kind, InstKind::Call(f, _) if f.fid() == entry))
                .map(move |(at, _)| (b.id, at))
        })
        .collect();
    if sites.is_empty() {
        return;
    }
    let loops = LoopAnalysis::compute(func, &DominatorTree::compute(func));
    // later sites first: a split moves only what follows its call, so
    // the positions of the earlier ones in the same block hold
    for &(block, at) in sites.iter().rev() {
        if loops.nest_depth(block) == 0 {
            stats.kept += 1;
            continue;
        }
        open(func, block, at, free);
        stats.opened += 1;
    }
}

/// `block`: … · the inline release, which ends in its join block |
/// join: what followed the call, and the block's old terminator.
fn open(func: &mut Function, block: BlockId, at: usize, free: FuncId) {
    let b = block.0 as usize;
    let tail = func.blocks[b].insts.split_off(at + 1);
    let call = func.blocks[b].insts.pop().expect("the call is at `at`");
    let InstKind::Call(_, args) = call.kind else {
        unreachable!("a site is a call")
    };
    let [Operand::Value(slot)] = args.as_slice() else {
        unreachable!("the Copy release takes the box's value-word pointer")
    };
    let term = std::mem::replace(&mut func.blocks[b].term, Terminator::Unreachable);
    let join = release_copy_inline(func, block, *slot, CallTarget::post_settle(free), false);
    let j = join.0 as usize;
    func.blocks[j].insts = tail;
    func.blocks[j].term = term;
}

#[cfg(test)]
mod tests;
