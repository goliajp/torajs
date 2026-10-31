//! AArch64 register names over the target-neutral register numbers.

use core::fmt;

use crate::reg::{Fpr, Gpr};

impl Gpr {
    pub const X0: Gpr = Gpr::new(0);
    pub const X1: Gpr = Gpr::new(1);
    pub const X2: Gpr = Gpr::new(2);
    pub const X3: Gpr = Gpr::new(3);
    pub const X4: Gpr = Gpr::new(4);
    pub const X5: Gpr = Gpr::new(5);
    pub const X6: Gpr = Gpr::new(6);
    pub const X7: Gpr = Gpr::new(7);
    pub const X8: Gpr = Gpr::new(8);
    pub const X9: Gpr = Gpr::new(9);
    pub const X10: Gpr = Gpr::new(10);
    pub const X11: Gpr = Gpr::new(11);
    pub const X12: Gpr = Gpr::new(12);
    pub const X13: Gpr = Gpr::new(13);
    pub const X14: Gpr = Gpr::new(14);
    pub const X15: Gpr = Gpr::new(15);
    pub const X16: Gpr = Gpr::new(16);
    pub const X17: Gpr = Gpr::new(17);
    /// Reserved on Apple platforms (Apple ARM64 ABI §3.2.6).
    pub const X18: Gpr = Gpr::new(18);
    pub const X19: Gpr = Gpr::new(19);
    pub const X20: Gpr = Gpr::new(20);
    pub const X21: Gpr = Gpr::new(21);
    pub const X22: Gpr = Gpr::new(22);
    pub const X23: Gpr = Gpr::new(23);
    pub const X24: Gpr = Gpr::new(24);
    pub const X25: Gpr = Gpr::new(25);
    pub const X26: Gpr = Gpr::new(26);
    pub const X27: Gpr = Gpr::new(27);
    pub const X28: Gpr = Gpr::new(28);
    /// Frame pointer per AAPCS64.
    pub const X29: Gpr = Gpr::new(29);
    /// Link register per AAPCS64.
    pub const X30: Gpr = Gpr::new(30);
    /// Stack pointer (encoded as register #31 in SP-context instructions).
    pub const SP: Gpr = Gpr::new(31);
    /// Zero register (encoded as register #31 in non-SP-context).
    pub const XZR: Gpr = Gpr::new(32);
}

impl Fpr {
    pub const V0: Fpr = Fpr::new(0);
    pub const V1: Fpr = Fpr::new(1);
    pub const V2: Fpr = Fpr::new(2);
    pub const V3: Fpr = Fpr::new(3);
    pub const V4: Fpr = Fpr::new(4);
    pub const V5: Fpr = Fpr::new(5);
    pub const V6: Fpr = Fpr::new(6);
    pub const V7: Fpr = Fpr::new(7);
    pub const V8: Fpr = Fpr::new(8);
    pub const V9: Fpr = Fpr::new(9);
    pub const V10: Fpr = Fpr::new(10);
    pub const V11: Fpr = Fpr::new(11);
    pub const V12: Fpr = Fpr::new(12);
    pub const V13: Fpr = Fpr::new(13);
    pub const V14: Fpr = Fpr::new(14);
    pub const V15: Fpr = Fpr::new(15);
    pub const V16: Fpr = Fpr::new(16);
    pub const V17: Fpr = Fpr::new(17);
    pub const V18: Fpr = Fpr::new(18);
    pub const V19: Fpr = Fpr::new(19);
    pub const V20: Fpr = Fpr::new(20);
    pub const V21: Fpr = Fpr::new(21);
    pub const V22: Fpr = Fpr::new(22);
    pub const V23: Fpr = Fpr::new(23);
    pub const V24: Fpr = Fpr::new(24);
    pub const V25: Fpr = Fpr::new(25);
    pub const V26: Fpr = Fpr::new(26);
    pub const V27: Fpr = Fpr::new(27);
    pub const V28: Fpr = Fpr::new(28);
    pub const V29: Fpr = Fpr::new(29);
    pub const V30: Fpr = Fpr::new(30);
    pub const V31: Fpr = Fpr::new(31);
}

/// The 5-bit field an AArch64 instruction encodes a register in.
pub trait Enc {
    fn idx(self) -> u32;
}

/// `X0..X30` encode as their number; register #31 is SP or XZR
/// depending on the instruction, so both encode as 31 (ARM ARM C5.1.5).
impl Enc for Gpr {
    fn idx(self) -> u32 {
        match self.number() {
            31 | 32 => 31,
            n => n as u32,
        }
    }
}

/// `V0..V31` encode as their number in every view (`B/H/S/D/Q`).
impl Enc for Fpr {
    fn idx(self) -> u32 {
        self.number() as u32
    }
}

impl fmt::Debug for Gpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.number() {
            31 => f.write_str("SP"),
            32 => f.write_str("XZR"),
            n => write!(f, "X{n}"),
        }
    }
}

impl fmt::Debug for Fpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "V{}", self.number())
    }
}
