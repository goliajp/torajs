//! AArch64 register file.
//!
//! Modeled per ARM ARM DDI 0487 §C1.2 + Apple's ARM64 Function Calling
//! Convention. We track GPRs and FPRs separately because the
//! instruction encoding namespaces them distinctly (Xn/Wn for ints,
//! Vn/Dn/Sn for floats); register #31 is overloaded as either SP or
//! XZR depending on instruction context — we model SP as its own
//! sentinel variant so the encoder can be context-explicit.

/// General-purpose 64-bit registers `x0..x30` (31 entries) + `sp` /
/// `xzr` sentinels.
///
/// Instruction-encoding index is `as u8` for `X0..X30`. Use `Self::SP`
/// or `Self::XZR` when the instruction context needs the #31 slot —
/// callers must know which (e.g. ADD encodes #31 as SP if `sf=1,
/// shift=00, imm12=0` else XZR; see ARM ARM C5.1.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
#[allow(dead_code)]
pub enum Gpr {
    X0 = 0,
    X1 = 1,
    X2 = 2,
    X3 = 3,
    X4 = 4,
    X5 = 5,
    X6 = 6,
    X7 = 7,
    X8 = 8,
    X9 = 9,
    X10 = 10,
    X11 = 11,
    X12 = 12,
    X13 = 13,
    X14 = 14,
    X15 = 15,
    X16 = 16,
    X17 = 17,
    /// Reserved on Apple platforms (Apple ARM64 ABI §3.2.6).
    X18 = 18,
    X19 = 19,
    X20 = 20,
    X21 = 21,
    X22 = 22,
    X23 = 23,
    X24 = 24,
    X25 = 25,
    X26 = 26,
    X27 = 27,
    X28 = 28,
    /// Frame pointer per AAPCS64.
    X29 = 29,
    /// Link register per AAPCS64.
    X30 = 30,
    /// Stack pointer (encoded as register #31 in SP-context instructions).
    SP = 31,
    /// Zero register (encoded as register #31 in non-SP-context).
    XZR = 32,
}

impl Gpr {
    /// 5-bit instruction-encoding index. SP and XZR both map to 31.
    pub const fn idx(self) -> u32 {
        match self {
            Gpr::SP | Gpr::XZR => 31,
            other => other as u32,
        }
    }
}

/// SIMD/FP 128-bit registers `v0..v31`. The same register slot is
/// addressable as `B/H/S/D/Q` (8/16/32/64/128-bit views); torajs uses
/// the 64-bit `D` view for `f64` arithmetic. The encoding index 0..31
/// is shared across views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
#[allow(dead_code)]
pub enum Fpr {
    V0 = 0,
    V1 = 1,
    V2 = 2,
    V3 = 3,
    V4 = 4,
    V5 = 5,
    V6 = 6,
    V7 = 7,
    V8 = 8,
    V9 = 9,
    V10 = 10,
    V11 = 11,
    V12 = 12,
    V13 = 13,
    V14 = 14,
    V15 = 15,
    V16 = 16,
    V17 = 17,
    V18 = 18,
    V19 = 19,
    V20 = 20,
    V21 = 21,
    V22 = 22,
    V23 = 23,
    V24 = 24,
    V25 = 25,
    V26 = 26,
    V27 = 27,
    V28 = 28,
    V29 = 29,
    V30 = 30,
    V31 = 31,
}

impl Fpr {
    pub const fn idx(self) -> u32 {
        self as u32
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
