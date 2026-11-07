//! The x86-64 prologue and epilogue of a [`FrameLayout`].
//!
//! ```text
//!   high addr
//!   ┌───────────────────────────┐
//!   │  return address           │  pushed by the caller's call
//!   │  saved rbp                │  push rbp            ← new rbp
//!   │  saved callee-saved GPRs  │  push, in pool order
//!   │  pad to 16, if any        │  ┐ sub rsp, frame_size - pushes
//!   │  spill + alloca region    │  ┘ offsets [0, alloca_bytes)
//!   └───────────────────────────┘  ← new rsp, 16-aligned
//!   low addr
//! ```
//!
//! The caller's call leaves rsp 8 below a 16-byte boundary; `push rbp`
//! restores the alignment, and the pushes plus the carve add up to
//! `frame_size`, a multiple of 16. The frame record (return address and
//! saved rbp, rbp pointing at it) has the shape of the AArch64 one, so
//! the backtrace walks both alike. The area below rsp (System V's red
//! zone) is never used. Unlike [`FrameLayout`]'s own picture, the pad
//! sits below the saved registers, where pushes leave it; nothing
//! addresses the save area by offset.
//!
//! System V preserves no xmm register across a call, so the
//! floating-point save mask is always empty here.

use torajs_x86::{Gpr as X, Insn, add_ri, mov_rr, pop_r, push_r, sub_ri, xor32_rr};

use super::regs::gpr;
use crate::frame::FrameLayout;
use crate::isa::Isa;
use crate::reg::Gpr;

pub(super) fn put(code: &mut Vec<u8>, insn: Insn) {
    code.extend_from_slice(insn.as_bytes());
}

/// The callee-saved registers the frame saves, in push order.
pub(super) fn saved<C: Isa>(frame: &FrameLayout) -> impl DoubleEndedIterator<Item = Gpr> + '_ {
    (C::CALLEE_SAVED_SCRATCH.iter().copied())
        .filter(|g| frame.callee_saved_gpr_mask & (1 << g.number()) != 0)
}

/// Bytes the prologue subtracts from rsp after its pushes.
fn carve(frame: &FrameLayout) -> i32 {
    let pushed = 8 * frame.callee_saved_gpr_mask.count_ones();
    i32::try_from(frame.frame_size() - pushed).expect("frame below 2 GiB")
}

/// The prologue; nothing for a trivial frame.
pub(super) fn prologue<C: Isa>(frame: &FrameLayout, code: &mut Vec<u8>) {
    if frame.is_trivial() {
        return;
    }
    put(code, push_r(X::Rbp));
    put(code, mov_rr(X::Rbp, X::Rsp));
    for g in saved::<C>(frame) {
        put(code, push_r(gpr(g)));
    }
    let carve = carve(frame);
    if carve > 0 {
        put(code, sub_ri(X::Rsp, carve));
    }
    if let Some(g) = frame.zeroed {
        put(code, xor32_rr(gpr(g), gpr(g)));
    }
}

/// Where incoming stack slot 0 sits from this frame's rsp: past the
/// return address and the caller's home area, and the saved rbp and
/// this frame when there is one.
pub(super) fn in_slot_base<C: Isa>(frame: &FrameLayout) -> u32 {
    C::SHADOW_BYTES
        + if frame.is_trivial() {
            8
        } else {
            frame.frame_size() + 16
        }
}

/// The epilogue, up to and without the `ret`; nothing for a trivial
/// frame.
pub(super) fn epilogue<C: Isa>(frame: &FrameLayout, code: &mut Vec<u8>) {
    if frame.is_trivial() {
        return;
    }
    let carve = carve(frame);
    if carve > 0 {
        put(code, add_ri(X::Rsp, carve));
    }
    for g in saved::<C>(frame).rev() {
        put(code, pop_r(gpr(g)));
    }
    put(code, pop_r(X::Rbp));
}
