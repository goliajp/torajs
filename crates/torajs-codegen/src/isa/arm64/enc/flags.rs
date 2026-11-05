//! Flag-setting integer arithmetic on registers.

use crate::isa::arm64::Enc;
use crate::reg::Gpr;

/// ADDS Xd, Xn, Xm, LSL #0 — add, set NZCV; with Rd = XZR it is
/// `CMN Xn, Xm`. ARM ARM C6.2.8 (shifted register, sf = 1, op = 0,
/// S = 1).
pub fn adds_reg(rd: Gpr, rn: Gpr, rm: Gpr) -> u32 {
    0xAB00_0000 | (rm.idx() << 16) | (rn.idx() << 5) | rd.idx()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_matches_arm_arm() {
        // adds x0, x1, x2 / cmn x9, x9 (adds xzr, x9, x9)
        assert_eq!(adds_reg(Gpr::X0, Gpr::X1, Gpr::X2), 0xAB02_0020);
        assert_eq!(adds_reg(Gpr::XZR, Gpr::X9, Gpr::X9), 0xAB09_013F);
    }
}
