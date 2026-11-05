//! `FpToInt32`: ECMA-262 ToInt32 of an f64, with FEAT_JSCVT's
//! `fjcvtzs` where the target has it and from `fcvtzs` and the bit
//! pattern where it does not.

use torajs_core::ssa::{Inst, Operand};

use super::operand::materialize_operand_fpr;
use super::{
    FP_SCRATCH_LHS, OP_SCRATCH_LHS, OP_SCRATCH_RESULT_GPR, OP_SCRATCH_RHS, write_def_spill_gpr,
    write_u32,
};
use crate::isa::arm64::enc::{
    adds_reg, and_imm, b_cond_imm19, cmp_imm, cond, csel_cond, fcvtzs_x_d, fjcvtzs_w_d,
    fmov_x_from_d, logical_imm, lslv_reg, lsr_imm, sub_imm, sub_reg, sxtw_x_w,
};
use crate::reg::{Fpr, Gpr};
use crate::regalloc::Assignment;

/// FpToInt32 Operand → Gpr: ToInt32 in the low 32 bits, then SXTW
/// Xd, Wd so the i64 carries the sign-extended int32 every bitwise
/// consumer expects; without `sext` when no use reads the upper half
/// (low32.rs), which then holds no promised value. `jscvt`: the
/// target has FEAT_JSCVT.
pub(super) fn emit_fp_to_int32(
    bytes: &mut Vec<u8>,
    inst: &Inst,
    src: &Operand,
    alloc: &Assignment,
    (sext, jscvt): (bool, bool),
) {
    let result_vid = inst.result.expect("FpToInt32 must have a result");
    let (dst, spill_off) = alloc.def_gpr(result_vid, OP_SCRATCH_RESULT_GPR);
    let src_fpr = materialize_operand_fpr(bytes, src, FP_SCRATCH_LHS, OP_SCRATCH_LHS, alloc);
    if jscvt {
        write_u32(bytes, fjcvtzs_w_d(dst, src_fpr));
    } else {
        for w in to_int32_words(dst, src_fpr) {
            write_u32(bytes, w);
        }
    }
    if sext {
        write_u32(bytes, sxtw_x_w(dst, dst));
    }
    write_def_spill_gpr(bytes, spill_off, dst);
}

/// ToInt32 of `x` into the low 32 bits of `dst` without FEAT_JSCVT,
/// through the two operand scratch registers, which the allocator
/// never hands out. `fcvtzs` truncates and saturates (NaN to 0); below
/// 2^62 in magnitude its low 32 bits are the answer, and `dst + dst`
/// does not overflow. Above, the integer is `frac << (exp - 1075)`
/// with that shift at least 10, so its low 32 bits come from the
/// fraction field alone (the implicit bit and the exponent land past
/// bit 61): zero once the shift passes 31, the infinities included,
/// else the raw bits shifted, negated for a negative input.
fn to_int32_words(dst: Gpr, x: Fpr) -> [u32; 13] {
    let (bits, shift) = (OP_SCRATCH_LHS, OP_SCRATCH_RHS);
    let exp_mask = logical_imm(0x7FF).expect("0x7ff is a logical immediate");
    [
        fcvtzs_x_d(dst, x),
        adds_reg(Gpr::XZR, dst, dst),
        // past the ten words of the large path
        b_cond_imm19(cond::VC, 11 * 4),
        fmov_x_from_d(bits, x),
        lsr_imm(shift, bits, 52),
        and_imm(shift, shift, exp_mask),
        sub_imm(shift, shift, 1075),
        lslv_reg(dst, bits, shift),
        cmp_imm(shift, 31),
        csel_cond(dst, Gpr::XZR, dst, cond::HI),
        sub_reg(shift, Gpr::XZR, dst),
        cmp_imm(bits, 0),
        csel_cond(dst, shift, dst, cond::LT),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_overflow_branch_lands_just_past_the_large_path() {
        let w = to_int32_words(Gpr::X0, Fpr::V0);
        assert_eq!(w[2] & 0xFF00_001F, 0x5400_0000 | cond::VC as u32);
        let target = 2 + ((w[2] >> 5) & 0x7_FFFF) as usize;
        assert_eq!(target, w.len());
    }

    #[test]
    fn the_hot_path_is_convert_overflow_test_branch() {
        // fcvtzs x3, d1 / adds xzr, x3, x3 / b.vc
        let w = to_int32_words(Gpr::X3, Fpr::V1);
        assert_eq!(w[0], 0x9E78_0023);
        assert_eq!(w[1], 0xAB03_007F);
    }
}
