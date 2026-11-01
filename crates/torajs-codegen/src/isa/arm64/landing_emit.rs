//! A block's opening: the frame and parameter moves at the
//! shrink-wrap save point ([`super::landing`] decides which block
//! that is).

use torajs_core::ssa::Block;

use super::entry::emit_param_entry_moves;
use super::landing::block_alloc;
use crate::frame::FrameLayout;
use crate::regalloc::Assignment;
use crate::shrink_wrap::ShrinkWrap;

/// The register assignment and frame a block runs under, opening the
/// frame where shrink-wrapping put its save point: the blocks ahead of
/// it run frameless (see shrink_wrap.rs).
pub(super) fn open_block<'a>(
    bytes: &mut Vec<u8>,
    block: &Block,
    shrink: &'a Option<ShrinkWrap>,
    alloc: &'a Assignment,
    frame: &'a FrameLayout,
    frameless: &'a FrameLayout,
) -> (&'a Assignment, &'a FrameLayout) {
    match block_alloc(shrink, block.id, alloc) {
        Some((alloc, pre)) => (alloc, if pre { frameless } else { frame }),
        None => {
            let sw = shrink
                .as_ref()
                .expect("only a save point opens the frame here");
            frame.emit_prologue(bytes);
            emit_param_entry_moves(bytes, &sw.entry_moves);
            (alloc, frame)
        }
    }
}
