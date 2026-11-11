//! Casts. The integer / double conversions give AArch64's results
//! where SSE's differ: `fcvtzs` saturates and maps NaN to 0, where
//! `cvttsd2si` answers `i64::MIN` for every out-of-range input, and
//! `fjcvtzs` (ECMA-262 ToInt32) wraps modulo 2^32.

use torajs_core::ssa::{Operand, ValueId};
use torajs_x86::{
    Cond, Gpr as X, Xmm, and32_ri, cmovcc_rr, cmp_ri, cmp32_ri, cvtsi2sd_xr, cvttsd2si_rx, mov_rm,
    mov_rr, mov32_rm, mov32_rr, movq_rx, movq_xr, movsd_xm, movsxd_rr, neg32_r, not_r, sar_ri,
    shl_rcl, shr_ri, sub32_ri, test_rr, ucomisd_xx, xor_rr, xor32_rr, xorpd_xx,
};

use super::frame::put;
use super::operand::{
    FpScratch, LHS, RHS, TMP, def_gpr, def_xmm, gpr_in, seq, spilled, store_gpr, store_xmm, unless,
    xmm_in,
};
use crate::isa::Isa;
use crate::regalloc::Assignment;

/// `r = bits of the f64 op`; from a spill slot, a plain load.
pub(super) fn f64_bits<C: Isa>(code: &mut Vec<u8>, r: ValueId, op: &Operand, alloc: &Assignment) {
    let (dst, spill) = def_gpr(alloc, r);
    match spilled(op, alloc) {
        Some(m) => put(code, mov_rm(dst, m)),
        None => {
            let x = xmm_in(code, op, C::FLHS, LHS, alloc);
            put(code, movq_rx(dst, x));
        }
    }
    store_gpr(code, dst, spill);
}

/// `r = the f64 whose bits are op`.
pub(super) fn bits_f64<C: Isa>(code: &mut Vec<u8>, r: ValueId, op: &Operand, alloc: &Assignment) {
    let (dst, spill) = def_xmm::<C>(alloc, r);
    match spilled(op, alloc) {
        Some(m) => put(code, movsd_xm(dst, m)),
        None => {
            let g = gpr_in(code, op, LHS, alloc);
            put(code, movq_xr(dst, g));
        }
    }
    store_xmm(code, dst, spill);
}

/// `r = (f64) op`. The zeroing `xorpd` cuts `cvtsi2sd`'s dependence on
/// the old upper half of the register.
pub(super) fn si_to_fp<C: Isa>(code: &mut Vec<u8>, r: ValueId, op: &Operand, alloc: &Assignment) {
    let (dst, spill) = def_xmm::<C>(alloc, r);
    let rn = gpr_in(code, op, LHS, alloc);
    put(code, xorpd_xx(dst, dst));
    put(code, cvtsi2sd_xr(dst, rn));
    store_xmm(code, dst, spill);
}

/// `r = (i64) op`, truncated, saturating, NaN to 0.
pub(super) fn fp_to_si<C: Isa>(code: &mut Vec<u8>, r: ValueId, op: &Operand, alloc: &Assignment) {
    let (dst, spill) = def_gpr(alloc, r);
    let x = xmm_in(code, op, C::FLHS, LHS, alloc);
    trunc_sat(code, dst, x, (TMP, RHS));
    store_gpr(code, dst, spill);
}

/// `dst = (i64) x`, truncated, saturating, NaN to 0, through the
/// scratch registers `sign` and `zero`, which may be one register.
/// `cvttsd2si`'s `i64::MIN` is the one result `cmp dst, 1` overflows
/// on; there, a non-negative input becomes `i64::MAX` (`MIN ^ !sign`)
/// and NaN 0.
pub(super) fn trunc_sat(code: &mut Vec<u8>, dst: X, x: Xmm, (sign, zero): (X, X)) {
    put(code, cvttsd2si_rx(dst, x));
    put(code, cmp_ri(dst, 1));
    let fix = seq(&[
        movq_rx(sign, x),
        sar_ri(sign, 63),
        not_r(sign),
        xor_rr(dst, sign),
        xor32_rr(zero, zero),
        ucomisd_xx(x, x),
        cmovcc_rr(Cond::P, dst, zero),
    ]);
    unless(code, Cond::No, &fix);
}

/// `r = ToInt32(op)`, sign-extended. Below 2^63 in magnitude the
/// truncation's low 32 bits are the answer. Above, the value is
/// `frac << (exp - 1075)` with that shift at least 11, so the low 32
/// bits come from the fraction field alone (the implicit bit and the
/// exponent land past bit 62): zero once the shift passes 31, NaN and
/// the infinities included, else the raw bits shifted, negated for a
/// negative input.
pub(super) fn fp_to_int32<C: Isa>(
    code: &mut Vec<u8>,
    r: ValueId,
    op: &Operand,
    alloc: &Assignment,
) {
    let (dst, spill) = def_gpr(alloc, r);
    let x = xmm_in(code, op, C::FLHS, LHS, alloc);
    put(code, cvttsd2si_rx(dst, x));
    put(code, cmp_ri(dst, 1));
    let neg = seq(&[neg32_r(dst)]);
    let mut shifted = seq(&[
        mov_rr(TMP, LHS),
        shl_rcl(LHS),
        mov32_rr(dst, LHS),
        test_rr(TMP, TMP),
    ]);
    unless(&mut shifted, Cond::Ns, &neg);
    let mut large = seq(&[
        movq_rx(LHS, x),
        mov_rr(RHS, LHS),
        shr_ri(RHS, 52),
        and32_ri(RHS, 0x7FF),
        sub32_ri(RHS, 1075),
        xor32_rr(dst, dst),
        cmp32_ri(RHS, 31),
    ]);
    unless(&mut large, Cond::A, &shifted);
    unless(code, Cond::No, &large);
    put(code, movsxd_rr(dst, dst));
    store_gpr(code, dst, spill);
}

/// `r = op & 1`: `ZExtBoolToI64` and `TruncI64ToBool`.
pub(super) fn low_bit(code: &mut Vec<u8>, r: ValueId, op: &Operand, alloc: &Assignment) {
    let (dst, spill) = def_gpr(alloc, r);
    load32(code, dst, op, alloc);
    put(code, and32_ri(dst, 1));
    store_gpr(code, dst, spill);
}

/// `r = op`'s low 32 bits, zero-extended.
pub(super) fn zext32(code: &mut Vec<u8>, r: ValueId, op: &Operand, alloc: &Assignment) {
    let (dst, spill) = def_gpr(alloc, r);
    load32(code, dst, op, alloc);
    store_gpr(code, dst, spill);
}

/// `dst32 = op32`, which zeroes the upper half.
fn load32(code: &mut Vec<u8>, dst: X, op: &Operand, alloc: &Assignment) {
    match spilled(op, alloc) {
        Some(m) => put(code, mov32_rm(dst, m)),
        None => {
            let g = gpr_in(code, op, LHS, alloc);
            put(code, mov32_rr(dst, g));
        }
    }
}
