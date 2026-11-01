//! Where a terminator lands in the block layout: whether it falls
//! through to the next block, and which way a CondBr branches so the hot
//! successor runs on the not-taken path.

use torajs_core::ssa::{BlockId, Terminator};

use super::landing::Landing;

/// The block being emitted, and the final identity of the block whose
/// code follows it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Next {
    pub(crate) here: BlockId,
    pub(crate) resolved: Option<BlockId>,
}

/// How a CondBr to `then_blk` / `else_blk` branches: whether on the
/// inverted condition, the (branch target, other successor) pair, and
/// whether a trailing B to the other successor follows.
pub(crate) fn cond_plan(
    landing: &Landing,
    next: Next,
    then_blk: BlockId,
    else_blk: BlockId,
) -> (bool, (BlockId, BlockId), bool) {
    let to_else = landing.resolve(else_blk);
    let else_falls = Some(to_else) == next.resolved;
    // Layout-driven flip: when the then-target is the fall-through
    // block, branch on the inverted predicate to the else-target
    // instead — the hot successor (loop bodies sit right after their
    // header) runs on the not-taken path and the trailing B disappears.
    let then_falls = !else_falls && Some(landing.resolve(then_blk)) == next.resolved;
    let trailing = !then_falls && !else_falls;
    // With no fall-through, a loop's back edge (to this block or to a
    // block on the path into it) takes the conditional branch and the
    // trailing B, run once on the way out, takes the exit: an iteration
    // pays one branch.
    let back_on_else = trailing
        && landing.goes_back(next.here, else_blk)
        && !landing.goes_back(next.here, then_blk);
    let invert = then_falls || back_on_else;
    let pair = if invert {
        (else_blk, then_blk)
    } else {
        (then_blk, else_blk)
    };
    (invert, pair, trailing)
}

/// `true` iff `term` can hand control to the next block in layout
/// without a branch — the same fall-through tests `emit_terminator`
/// uses to elide or flip its branches.
pub(crate) fn falls_through(term: &Terminator, landing: &Landing, next: Next) -> bool {
    let lands_next = |t: &BlockId| Some(landing.resolve(*t)) == next.resolved;
    match term {
        Terminator::Ret(_) | Terminator::Unreachable => false,
        Terminator::Br(t) => lands_next(t),
        Terminator::CondBr {
            then_blk, else_blk, ..
        } => lands_next(then_blk) || lands_next(else_blk),
    }
}
