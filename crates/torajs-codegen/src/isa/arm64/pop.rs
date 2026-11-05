//! Functions that release their own stack arguments
//! (compile/sibcall_pops.rs) as AArch64 code.
//!
//! Such a function taking `n` stack slots returns with sp `A` bytes
//! above where its caller had it, `A` its argument area: `8n` rounded
//! up to 16, so sp stays aligned. The epilogue's release of the frame
//! takes the area along (`FrameLayout::emit_epilogue_past`), a
//! frameless return block's included. A direct call to it is followed
//! by `sub sp, sp, #A`, which gives the calling frame back the outgoing
//! area the callee released.
//!
//! Only the module's direct calls enter such a function here: there is
//! no C entry in front of it for any other way in, so it starts where
//! its symbol does and a `BL` to it carries no addend.
//!
//! A call in tail position made by such a function, or to one, moves
//! the frame ([`move_frame`]): the callee's stack arguments go to the
//! top of the area this function's caller allocated and this function
//! releases, sp to them, and the callee's return lands its caller where
//! this function's own would have. The return address stays in x30. A
//! callee that releases nothing takes no stack argument then
//! (compile/sibcall.rs).

use super::OP_SCRATCH_LHS;
use super::entry::in_slot_base;
use super::frame::{add_sp, sub_sp};
use super::slot::{sp_ldr_x, sp_str_x};
use crate::frame::FrameLayout;
use crate::reg::Gpr;

/// Copies a stack argument while a frame moves: a reserved scratch
/// register, so no argument lane, not IP0 (a far slot's base) and not
/// IP1 (the fn pointer a `BR` waits in).
const COPY: Gpr = OP_SCRATCH_LHS;

/// The argument area of `n` stack slots.
pub(super) const fn area(n: u32) -> u32 {
    (8 * n + 15) & !15
}

/// After a direct call to a function that releases its `n` stack
/// slots: the outgoing area given back to this frame.
pub(super) fn give_back(bytes: &mut Vec<u8>, n: u32) {
    sub_sp(bytes, area(n));
}

/// In place of the epilogue, for a callee taking `n` stack slots that
/// wait in this frame's outgoing area (the arguments in their registers
/// already): the saved registers restored, the slots copied to the top
/// of the area this function's caller allocated and this function
/// releases, and sp on the first of them. Every write lands above sp,
/// and none on a slot still to be read: the outgoing area sits at the
/// bottom of the frame and is no smaller than the callee's, so a slot
/// moves up at least past the frame record, and they go from the last
/// down.
pub(super) fn move_frame(bytes: &mut Vec<u8>, frame: &FrameLayout, n: u32) {
    let args = in_slot_base(frame) + area(frame.pops) - area(n);
    frame.emit_restores(bytes);
    for j in (0..n).rev() {
        sp_ldr_x(bytes, COPY, 8 * j);
        sp_str_x(bytes, COPY, args + 8 * j);
    }
    add_sp(bytes, args);
}

#[cfg(test)]
#[path = "pop_tests.rs"]
mod tests;
