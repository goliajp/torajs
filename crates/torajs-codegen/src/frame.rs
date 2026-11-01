//! AAPCS64 stack frame protocol.
//!
//! The layout lives here; the prologue and epilogue that carve it are
//! the ISA's (`crate::isa::arm64::frame`).
//!
//! S1-S2: leaf-function-only — no Alloca, no calls, no spills, no
//! callee-save touched. For such fns the prologue / epilogue are
//! empty and the body runs in the caller's frame.
//!
//! S3-A2: Alloca lands. When the function has any `Alloca` /
//! `AllocaBytes`, we carve a 16-aligned region below saved FP/LR:
//!
//! ```text
//!   high addr
//!   ┌───────────────────────────┐  ← caller sp
//!   │  saved x29 (frame ptr)    │
//!   │  saved x30 (link reg)     │
//!   ├───────────────────────────┤  ← new x29 (frame ptr) ↓
//!   │  alloca region            │  ← `alloca_bytes` (16-aligned)
//!   └───────────────────────────┘  ← new sp
//!   low addr
//! ```
//!
//! Prologue:
//!   STP x29, x30, [sp, #-16]!     # save FP+LR, sp -= 16
//!   MOV x29, sp                   # FP = sp = saved-FP/LR location
//!   SUB sp, sp, #alloca_bytes     # carve alloca region (if > 0)
//!
//! Epilogue (reverse, runs immediately before RET):
//!   ADD sp, sp, #alloca_bytes     # release alloca region
//!   LDP x29, x30, [sp], #16       # restore FP+LR, sp += 16
//!   RET                           # (emitted by emit_terminator)
//!
//! Slot addressing: the K-th alloca's byte offset is its cumulative
//! position in the alloca region (slot 0 at `sp+0`, slot 1 at
//! `sp+slot0_size`, etc). `regalloc::Assignment::alloca_offset_of`
//! reports this offset.
//!
//! Spill slots / callee-save register handling lands in S3-B+ along
//! with full Linear Scan; this S3-A2 implementation only covers the
//! Alloca-region carve-out.

use crate::reg::Gpr;

/// Layout descriptor for a function's stack frame.
///
/// Memory layout (high → low address, after the prologue):
///
/// ```text
///   ┌───────────────────────────┐  ← caller sp
///   │  saved x29 / x30          │  STP, sp -= 16  → new x29
///   ├───────────────────────────┤
///   │  callee-save area         │  offsets [alloca_bytes, +cs_bytes)
///   ├───────────────────────────┤
///   │  spill region             │  ┐ offsets [0, alloca_bytes); the
///   │  alloca region            │  ┘ SSA-visible spill/alloca offsets
///   └───────────────────────────┘  ← new sp   SUB sp, #frame_size
/// ```
///
/// The callee-save area sits *above* the alloca/spill region so the
/// SSA-visible offsets (carved by `linear_scan` as `sp + off`) are
/// unaffected by how many callee-saved registers a call-crossing
/// allocation happened to need.
#[derive(Debug, Clone, Copy)]
pub struct FrameLayout {
    /// alloca + spill region bytes, 16-byte aligned per AAPCS64
    /// sp-alignment. The callee-save area is stacked above this.
    pub alloca_bytes: u32,
    /// Bitmask of the callee-saved GPRs (`Gpr::number`) this function
    /// must save/restore — the subset of `Arm64::CALLEE_SAVED_SCRATCH`
    /// the allocator handed to call-crossing values. 0 for leaf /
    /// non-crossing functions.
    pub callee_saved_gpr_mask: u32,
    /// Bitmask of the callee-saved FPRs (`Fpr::number`, from
    /// `Arm64::FP_CALLEE_SAVED_SCRATCH`) this function must
    /// save/restore (D-form, low 64 bits — AAPCS64 §5.1.2).
    pub callee_saved_fpr_mask: u32,
    /// True if the function makes any calls (any `BL`/`BLR` site) —
    /// forces FP/LR save in the prologue.
    pub uses_calls: bool,
    /// The prologue ends by zeroing this register, which the
    /// callee-save area saves (the throw register of a guarded reader,
    /// compile/throw_reg.rs).
    pub zeroed: Option<Gpr>,
}

impl FrameLayout {
    /// Trivial layout — no alloca, no calls, no callee-saves. S1-S2
    /// default.
    pub const fn leaf_no_spill() -> Self {
        Self {
            alloca_bytes: 0,
            callee_saved_gpr_mask: 0,
            callee_saved_fpr_mask: 0,
            uses_calls: false,
            zeroed: None,
        }
    }

    /// Build a frame layout from raw alloca+spill byte count with no
    /// callee-saved registers. Rounds up to the 16-byte sp-alignment.
    pub fn from_alloca_bytes(raw_alloca_bytes: u32, uses_calls: bool) -> Self {
        Self::with_callee_saved(raw_alloca_bytes, 0, 0, uses_calls)
    }

    /// Build a frame layout including a callee-save area. `gpr_mask` /
    /// `fpr_mask` are the `Gpr::number` / `Fpr::number` bitmasks of the
    /// callee-saved registers the allocator used for call-crossing
    /// values.
    pub fn with_callee_saved(
        raw_alloca_bytes: u32,
        callee_saved_gpr_mask: u32,
        callee_saved_fpr_mask: u32,
        uses_calls: bool,
    ) -> Self {
        let aligned = (raw_alloca_bytes + 15) & !15;
        Self {
            alloca_bytes: aligned,
            callee_saved_gpr_mask,
            callee_saved_fpr_mask,
            uses_calls,
            zeroed: None,
        }
    }

    /// Bytes occupied by the callee-save area (8 per saved register,
    /// pre-alignment).
    fn callee_saved_bytes(&self) -> u32 {
        (self.callee_saved_gpr_mask.count_ones() + self.callee_saved_fpr_mask.count_ones()) * 8
    }

    /// Total sp adjustment the prologue carves = alloca/spill region +
    /// callee-save area, rounded up to 16. `alloca_bytes` is already
    /// 16-aligned and callee-save bytes are 8-aligned, so this adds at
    /// most one 8-byte pad at the top of the callee-save area.
    pub fn frame_size(&self) -> u32 {
        (self.alloca_bytes + self.callee_saved_bytes() + 15) & !15
    }

    /// `true` when no prologue/epilogue code is needed.
    pub const fn is_trivial(&self) -> bool {
        self.alloca_bytes == 0
            && !self.uses_calls
            && self.callee_saved_gpr_mask == 0
            && self.callee_saved_fpr_mask == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaf_no_spill_is_trivial() {
        let f = FrameLayout::leaf_no_spill();
        assert!(f.is_trivial());
        assert_eq!(f.alloca_bytes, 0);
        assert!(!f.uses_calls);
    }

    #[test]
    fn from_alloca_bytes_rounds_to_16() {
        assert_eq!(FrameLayout::from_alloca_bytes(0, false).alloca_bytes, 0);
        assert_eq!(FrameLayout::from_alloca_bytes(1, false).alloca_bytes, 16);
        assert_eq!(FrameLayout::from_alloca_bytes(8, false).alloca_bytes, 16);
        assert_eq!(FrameLayout::from_alloca_bytes(16, false).alloca_bytes, 16);
        assert_eq!(FrameLayout::from_alloca_bytes(17, false).alloca_bytes, 32);
        assert_eq!(FrameLayout::from_alloca_bytes(48, false).alloca_bytes, 48);
    }

    #[test]
    fn nonzero_frame_is_not_trivial() {
        let f = FrameLayout::from_alloca_bytes(16, false);
        assert!(!f.is_trivial());
    }

    #[test]
    fn uses_calls_is_not_trivial_even_with_zero_frame() {
        let f = FrameLayout {
            alloca_bytes: 0,
            callee_saved_gpr_mask: 0,
            callee_saved_fpr_mask: 0,
            uses_calls: true,
            zeroed: None,
        };
        assert!(!f.is_trivial());
    }

    #[test]
    fn callee_saved_mask_makes_frame_non_trivial() {
        let f = FrameLayout::with_callee_saved(0, 1 << Gpr::X19.number(), 0, true);
        assert!(!f.is_trivial());
    }

    #[test]
    fn frame_size_stacks_callee_saves_above_alloca() {
        // 1 GPR (8 bytes) + alloca 16 → 24 → rounds to 32.
        let f = FrameLayout::with_callee_saved(16, 1 << Gpr::X19.number(), 0, true);
        assert_eq!(f.alloca_bytes, 16);
        assert_eq!(f.frame_size(), 32);
        // 2 GPRs (16 bytes) + no alloca → 16.
        let f = FrameLayout::with_callee_saved(
            0,
            (1 << Gpr::X19.number()) | (1 << Gpr::X20.number()),
            0,
            true,
        );
        assert_eq!(f.frame_size(), 16);
    }
}
