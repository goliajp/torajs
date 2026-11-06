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
//! A direct call from the module carries an addend that takes it past
//! the C entry in front of the body ([`c_entry`]); every other way in
//! (a fn value, a boxed entry, a table row, an exported name, the
//! runtime) reaches the function's first byte, that entry, which calls
//! the body as a C function would call one releasing nothing.
//!
//! A call in tail position made by such a function, or to one, moves
//! the frame ([`move_frame`]): the callee's stack arguments go to the
//! top of the area this function's caller allocated and this function
//! releases, sp to them, and the callee's return lands its caller where
//! this function's own would have. The return address stays in x30. A
//! callee that releases nothing takes no stack argument then
//! (compile/sibcall.rs).

use super::entry::in_slot_base;
use super::frame::{add_sp, sub_sp};
use super::slot::{sp_ldr_x, sp_str_x};
use super::{OP_SCRATCH_LHS, write_u32};
use crate::compile::{EmittedBody, loop_ranges};
use crate::frame::FrameLayout;
use crate::isa::arm64::enc::{add_imm, bl_imm26, ldp_post_index, nop, ret, stp_pre_index};
use crate::reg::Gpr;

/// Copies a stack argument while a frame moves: a reserved scratch
/// register, so no argument lane, not IP0 (a far slot's base) and not
/// IP1 (the fn pointer a `BR` waits in).
const COPY: Gpr = OP_SCRATCH_LHS;

/// The argument area of `n` stack slots.
pub(super) const fn area(n: u32) -> u32 {
    (8 * n + 15) & !15
}

/// The C entry of a function taking `n` stack slots, which its body
/// follows: a frame record, the `n` stack arguments copied from its own
/// incoming slots to `A` bytes below, a call to the body, which
/// releases them, and a return as from a C function. It runs to a
/// multiple of 16 bytes, so the body's blocks keep their alignment.
/// A caller that passed fewer arguments leaves whatever its frame holds
/// there; the copy only reads it.
pub(super) fn c_entry(n: u32) -> Vec<u8> {
    let a = area(n);
    let mut bytes = Vec::new();
    write_u32(&mut bytes, stp_pre_index(Gpr::X29, Gpr::X30, Gpr::SP, -16));
    write_u32(&mut bytes, add_imm(Gpr::X29, Gpr::SP, 0));
    sub_sp(&mut bytes, a);
    for j in 0..n {
        sp_ldr_x(&mut bytes, COPY, a + 16 + 8 * j);
        sp_str_x(&mut bytes, COPY, 8 * j);
    }
    let call = bytes.len();
    write_u32(&mut bytes, 0);
    write_u32(&mut bytes, ldp_post_index(Gpr::X29, Gpr::X30, Gpr::SP, 16));
    write_u32(&mut bytes, ret(Gpr::X30));
    while !bytes.len().is_multiple_of(16) {
        write_u32(&mut bytes, nop());
    }
    let to_body = bl_imm26((bytes.len() - call) as i32);
    bytes[call..call + 4].copy_from_slice(&to_body.to_le_bytes());
    bytes
}

/// The addend a `BL` or `B` to a function that releases its `n` stack
/// slots carries: past its C entry, to the body.
pub(super) fn to_body(n: u32) -> i32 {
    c_entry(n).len() as i32
}

/// `body` with the C entry of a function taking `n` stack slots in
/// front.
pub(super) fn with_c_entry(body: EmittedBody, n: u32) -> EmittedBody {
    loop_ranges::prepended(c_entry(n), body)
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
