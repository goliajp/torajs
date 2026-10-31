//! Register handles shared by the allocator and the emitters.
//!
//! [`Gpr`] and [`Fpr`] are physical register numbers in the target's
//! integer and floating-point register files; each ISA module names
//! them (`isa::arm64` for AArch64). Integer and floating-point
//! registers are tracked separately because the encodings namespace
//! them distinctly.

/// A register of the target's integer register file, by physical
/// number.
///
/// On AArch64, numbers 0..=30 are `X0..X30`; register #31 is
/// overloaded as SP or XZR depending on instruction context, so the
/// two get numbers 31 and 32 and both encode as 31 (ARM ARM C5.1.5).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Gpr(u8);

impl Gpr {
    pub(crate) const fn new(n: u8) -> Self {
        Gpr(n)
    }

    pub(crate) const fn number(self) -> u8 {
        self.0
    }

    /// 5-bit instruction-encoding index. SP and XZR both map to 31.
    pub const fn idx(self) -> u32 {
        match self.0 {
            31 | 32 => 31,
            n => n as u32,
        }
    }
}

/// A register of the target's floating-point / SIMD register file, by
/// physical number.
///
/// On AArch64 these are the 128-bit `v0..v31`. The same register slot
/// is addressable as `B/H/S/D/Q` (8/16/32/64/128-bit views); torajs
/// uses the 64-bit `D` view for `f64` arithmetic. The encoding index
/// is shared across views.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Fpr(u8);

impl Fpr {
    pub(crate) const fn new(n: u8) -> Self {
        Fpr(n)
    }

    pub(crate) const fn number(self) -> u8 {
        self.0
    }

    pub const fn idx(self) -> u32 {
        self.0 as u32
    }
}

/// Unified register handle. Allocator decides per-value whether the
/// value lives in a GPR, an FPR, or — when the live-value pressure
/// exceeds the scratch pool — a stack spill slot. Spill offsets are
/// sp-relative byte offsets carved by `linear_scan::allocate_linear_scan`
/// out of the spill region of the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reg {
    Gpr(Gpr),
    Fpr(Fpr),
    /// 64-bit int / pointer value lives at `sp + offset` (frame is
    /// stable for the function lifetime; `offset` is absolute).
    SpillGpr(u32),
    /// 64-bit f64 value lives at `sp + offset`.
    SpillFpr(u32),
}

impl Reg {
    /// Extract the GPR view. Panics on FPR or any spilled slot — call
    /// sites that may receive a spilled value should use the
    /// `Assignment::def_gpr` / `materialize_operand_gpr` paths instead
    /// of `as_gpr()` so the LDR/STR is emitted at the right spot.
    pub fn as_gpr(self) -> Gpr {
        match self {
            Reg::Gpr(g) => g,
            Reg::Fpr(f) => panic!("expected Gpr, got Fpr({f:?})"),
            Reg::SpillGpr(off) => {
                panic!("expected Gpr, got SpillGpr(sp+{off}) — use def_gpr / materialize path")
            }
            Reg::SpillFpr(off) => panic!("expected Gpr, got SpillFpr(sp+{off})"),
        }
    }

    /// Extract the FPR view. Panics on GPR or any spilled slot.
    pub fn as_fpr(self) -> Fpr {
        match self {
            Reg::Fpr(f) => f,
            Reg::Gpr(g) => panic!("expected Fpr, got Gpr({g:?})"),
            Reg::SpillFpr(off) => {
                panic!("expected Fpr, got SpillFpr(sp+{off}) — use def_fpr / materialize path")
            }
            Reg::SpillGpr(off) => panic!("expected Fpr, got SpillGpr(sp+{off})"),
        }
    }

    /// Returns the sp-relative byte offset if this is a GPR-class
    /// spill slot, else `None`.
    pub fn spill_gpr_offset(self) -> Option<u32> {
        match self {
            Reg::SpillGpr(off) => Some(off),
            _ => None,
        }
    }

    /// Returns the sp-relative byte offset if this is an FPR-class
    /// spill slot, else `None`.
    pub fn spill_fpr_offset(self) -> Option<u32> {
        match self {
            Reg::SpillFpr(off) => Some(off),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idx_matches_repr() {
        assert_eq!(Gpr::X0.idx(), 0);
        assert_eq!(Gpr::X9.idx(), 9);
        assert_eq!(Gpr::X29.idx(), 29);
        assert_eq!(Gpr::X30.idx(), 30);
    }

    #[test]
    fn sp_and_xzr_both_encode_as_31() {
        assert_eq!(Gpr::SP.idx(), 31);
        assert_eq!(Gpr::XZR.idx(), 31);
    }

    #[test]
    fn fpr_idx_matches_repr() {
        assert_eq!(Fpr::V0.idx(), 0);
        assert_eq!(Fpr::V8.idx(), 8);
        assert_eq!(Fpr::V31.idx(), 31);
    }

    #[test]
    fn reg_spill_variants_carry_offset() {
        assert_eq!(Reg::SpillGpr(48).spill_gpr_offset(), Some(48));
        assert_eq!(Reg::SpillFpr(32).spill_fpr_offset(), Some(32));
        assert_eq!(Reg::Gpr(Gpr::X0).spill_gpr_offset(), None);
        assert_eq!(Reg::Fpr(Fpr::V0).spill_fpr_offset(), None);
    }

    #[test]
    #[should_panic(expected = "got SpillGpr")]
    fn spill_gpr_panics_on_as_gpr() {
        // Catching this panic catches the bug where an emitter forgot
        // to take the LS-3 spill path and tried to read a SpillGpr as
        // if it were a real Gpr.
        let _ = Reg::SpillGpr(8).as_gpr();
    }
}
