//! The x86-64 prologue and epilogue of a [`FrameLayout`].
//!
//! ```text
//!   high addr
//!   ┌───────────────────────────┐
//!   │  return address           │  pushed by the caller's call
//!   │  saved rbp                │  push rbp            ← new rbp
//!   │  saved callee-saved GPRs  │  push, in pool order
//!   │  pad to 16, if any        │  ┐ sub rsp, frame_size - pushes
//!   │  saved callee-saved xmm   │  │ movaps, 16 bytes each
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
//! A convention that preserves xmm registers (Microsoft x64: all 128
//! bits of xmm6-xmm15) has each saved whole in a 16-byte slot at
//! `alloca_bytes + 16k`, in pool order, 16-aligned since `alloca_bytes`
//! and rsp are; System V preserves none, so its save mask is always
//! empty.

use torajs_x86::{
    Gpr as X, Insn, Mem, add_ri, mov_rr, movaps_mx, movaps_xm, pop_r, push_r, sub_ri, xor32_rr,
};

use super::regs::{gpr, xmm};
use crate::frame::FrameLayout;
use crate::isa::Isa;
use crate::reg::{Fpr, Gpr};
use crate::unwind::Step;

pub(super) fn put(code: &mut Vec<u8>, insn: Insn) {
    code.extend_from_slice(insn.as_bytes());
}

/// The callee-saved registers the frame saves, in push order.
pub(super) fn saved<C: Isa>(frame: &FrameLayout) -> impl DoubleEndedIterator<Item = Gpr> + '_ {
    (C::CALLEE_SAVED_SCRATCH.iter().copied())
        .filter(|g| frame.callee_saved_gpr_mask & (1 << g.number()) != 0)
}

/// The callee-saved xmm registers the frame saves, each with its slot.
pub(super) fn saved_xmm<C: Isa>(frame: &FrameLayout) -> impl Iterator<Item = (Fpr, Mem)> + '_ {
    saved_xmm_at::<C>(frame).map(|(f, off)| (f, rsp_at(off)))
}

/// [`saved_xmm`] with each slot's offset from rsp.
fn saved_xmm_at<C: Isa>(frame: &FrameLayout) -> impl Iterator<Item = (Fpr, u32)> + '_ {
    const { assert!(C::FP_CALLEE_SAVED_SCRATCH.is_empty() || C::FP_SAVE_BYTES == 16) };
    (C::FP_CALLEE_SAVED_SCRATCH.iter().copied())
        .filter(|f| frame.callee_saved_fpr_mask & (1 << f.number()) != 0)
        .zip(0..)
        .map(|(f, k)| (f, frame.alloca_bytes + 16 * k))
}

fn rsp_at(off: u32) -> Mem {
    Mem::base_disp(X::Rsp, i32::try_from(off).expect("frame below 2 GiB"))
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
    for (insn, _) in prologue_steps::<C>(frame) {
        put(code, insn);
    }
    if let Some(g) = frame.zeroed {
        put(code, xor32_rr(gpr(g), gpr(g)));
    }
}

/// The instructions of the prologue of a non-trivial frame, each with
/// what an unwinder undoes of it.
pub(super) fn prologue_steps<C: Isa>(
    frame: &FrameLayout,
) -> impl Iterator<Item = (Insn, Option<Step>)> + '_ {
    let carve = carve(frame);
    let pushes = saved::<C>(frame).map(|g| (push_r(gpr(g)), Some(Step::Push(g.number()))));
    let alloc = (carve > 0).then(|| (sub_ri(X::Rsp, carve), Some(Step::Alloc(carve as u32))));
    let saves = saved_xmm_at::<C>(frame).map(|(f, off)| {
        (
            movaps_mx(rsp_at(off), xmm(f)),
            Some(Step::SaveVector(f.number(), off)),
        )
    });
    [
        (push_r(X::Rbp), Some(Step::Push(Gpr::RBP.number()))),
        (mov_rr(X::Rbp, X::Rsp), None),
    ]
    .into_iter()
    .chain(pushes)
    .chain(alloc)
    .chain(saves)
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
    restore_xmm::<C>(frame, code);
    let carve = carve(frame);
    if carve > 0 {
        put(code, add_ri(X::Rsp, carve));
    }
    for g in saved::<C>(frame).rev() {
        put(code, pop_r(gpr(g)));
    }
    put(code, pop_r(X::Rbp));
}

/// The saved xmm registers reloaded from their slots.
pub(super) fn restore_xmm<C: Isa>(frame: &FrameLayout, code: &mut Vec<u8>) {
    for (f, m) in saved_xmm::<C>(frame) {
        put(code, movaps_xm(xmm(f), m));
    }
}
