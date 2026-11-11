//! The stack frame layout a function's prologue carves, the same for
//! every target.
//!
//! The layout lives here; each ISA emits the prologue and epilogue
//! that carve it (`crate::isa::arm64::frame`,
//! `crate::isa::x86_64::frame`). A frame that allocates nothing, makes
//! no call and saves no register is trivial: it emits neither, and the
//! body runs in the caller's frame.
//!
//! Otherwise the frame keeps a frame record (saved frame pointer and
//! return address, the frame pointer pointing at it) and, below it,
//! the callee-save area and the spill + alloca region, the stack
//! pointer left 16-aligned. A spill or alloca slot is addressed as
//! `sp + offset`, its offset from `regalloc::Assignment`.

use crate::reg::Gpr;

/// Layout descriptor for a function's stack frame.
///
/// Memory layout (high → low address, after the prologue):
///
/// ```text
///   ┌───────────────────────────┐  ← caller sp
///   │  frame record             │  → new frame pointer
///   ├───────────────────────────┤
///   │  callee-save area         │  offsets [alloca_bytes, +cs_bytes)
///   ├───────────────────────────┤
///   │  spill region             │  ┐ offsets [0, alloca_bytes); the
///   │  alloca region            │  ┘ SSA-visible spill/alloca offsets
///   └───────────────────────────┘  ← new sp, frame_size below
/// ```
///
/// The callee-save area sits *above* the alloca/spill region so the
/// SSA-visible offsets (carved by `linear_scan` as `sp + off`) are
/// unaffected by how many callee-saved registers a call-crossing
/// allocation happened to need.
#[derive(Debug, Clone, Copy)]
pub struct FrameLayout {
    /// alloca + spill region bytes, 16-aligned to keep the stack
    /// pointer aligned. The callee-save area is stacked above this.
    pub alloca_bytes: u32,
    /// Bitmask of the callee-saved GPRs (`Gpr::number`) this function
    /// must save/restore — the subset of the ISA's
    /// `CALLEE_SAVED_SCRATCH` the allocator handed to call-crossing
    /// values. 0 for leaf / non-crossing functions.
    pub callee_saved_gpr_mask: u32,
    /// Bitmask of the callee-saved FPRs (`Fpr::number`, from the ISA's
    /// `FP_CALLEE_SAVED_SCRATCH`) this function must save/restore,
    /// `fpr_save_bytes` each.
    pub callee_saved_fpr_mask: u32,
    /// The bytes a saved FPR takes: the ISA's `FP_SAVE_BYTES`, the part
    /// of the register the convention preserves.
    pub fpr_save_bytes: u32,
    /// True if the function makes any call — forces the frame record.
    pub uses_calls: bool,
    /// The prologue ends by zeroing this register, which the
    /// callee-save area saves (the throw register of a guarded reader,
    /// compile/throw_reg.rs).
    pub zeroed: Option<Gpr>,
    /// The incoming stack-argument slots above the frame that every
    /// caller fills and a sibling call may overwrite with its callee's
    /// stack arguments (compile/sibcall_slots.rs).
    pub in_slots: u32,
    /// The incoming stack-argument slots the function releases itself
    /// on return, 0 when its callers do (compile/sibcall_pops.rs).
    pub pops: u32,
}

impl FrameLayout {
    /// Trivial layout — no alloca, no calls, no callee-saves.
    pub const fn leaf_no_spill() -> Self {
        Self {
            alloca_bytes: 0,
            callee_saved_gpr_mask: 0,
            callee_saved_fpr_mask: 0,
            fpr_save_bytes: 8,
            uses_calls: false,
            zeroed: None,
            in_slots: 0,
            pops: 0,
        }
    }

    /// Build a frame layout from raw alloca+spill byte count with no
    /// callee-saved registers. Rounds up to the 16-byte sp-alignment.
    pub const fn from_alloca_bytes(raw_alloca_bytes: u32, uses_calls: bool) -> Self {
        Self::with_callee_saved(raw_alloca_bytes, 0, 0, uses_calls)
    }

    /// Build a frame layout including a callee-save area. `gpr_mask` /
    /// `fpr_mask` are the `Gpr::number` / `Fpr::number` bitmasks of the
    /// callee-saved registers the allocator used for call-crossing
    /// values; an FPR takes 8 bytes unless `fpr_save_bytes` is set.
    pub const fn with_callee_saved(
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
            fpr_save_bytes: 8,
            uses_calls,
            zeroed: None,
            in_slots: 0,
            pops: 0,
        }
    }

    /// Bytes occupied by the callee-save area (8 per saved GPR,
    /// `fpr_save_bytes` per saved FPR, pre-alignment).
    fn callee_saved_bytes(&self) -> u32 {
        self.callee_saved_gpr_mask.count_ones() * 8
            + self.callee_saved_fpr_mask.count_ones() * self.fpr_save_bytes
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
            fpr_save_bytes: 8,
            uses_calls: true,
            zeroed: None,
            in_slots: 0,
            pops: 0,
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
