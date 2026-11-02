//! Casts, checked against the encoder and against GNU as (`as --64`,
//! Intel syntax) bytes written out literally.

use torajs_core::ssa::{InstKind, Operand, Type};
use torajs_x86::{
    Cond, Gpr as X, Insn, Mem, Xmm, and32_ri, cmovcc_rr, cmp_ri, cmp32_ri, cvtsi2sd_xr,
    cvttsd2si_rx, jcc_rel8, mov_rm, mov_rr, mov32_rm, mov32_rr, movq_rx, movq_xr, movsxd_rr,
    neg32_r, not_r, sar_ri, shl_rcl, shr_ri, sub32_ri, test_rr, ucomisd_xx, xor_rr, xor32_rr,
    xorpd_xx,
};

use super::tests::{bytes, check, one};
use crate::reg::{Fpr, Gpr, Reg};

const I: Type = Type::I64;
const F: Type = Type::F64;

fn g(r: Gpr) -> Reg {
    Reg::Gpr(r)
}

fn f(r: Fpr) -> Reg {
    Reg::Fpr(r)
}

fn v(i: u32) -> Operand {
    Operand::Value(torajs_core::ssa::ValueId(i))
}

fn at(base: X, d: i32) -> Mem {
    Mem::base_disp(base, d)
}

fn emit(types: &[Type], kind: InstKind, homes: &[(u32, Reg)]) -> Vec<u8> {
    one(types, kind, homes, &[]).expect("covered")
}

#[test]
fn bit_casts_and_widenings() {
    let homes = [(0, f(Fpr::XMM5)), (1, g(Gpr::R10))];
    let got = emit(&[F, I], InstKind::BitCastF64ToI64(v(0)), &homes);
    check(
        &got,
        &[movq_rx(X::R10, Xmm::Xmm5)],
        &[0x66, 0x49, 0x0F, 0x7E, 0xEA],
    );
    let homes = [(0, Reg::SpillFpr(8)), (1, g(Gpr::R10))];
    let got = emit(&[F, I], InstKind::BitCastF64ToI64(v(0)), &homes);
    check(
        &got,
        &[mov_rm(X::R10, at(X::Rsp, 8))],
        &[0x4C, 0x8B, 0x54, 0x24, 0x08],
    );
    let homes = [(0, g(Gpr::R12)), (1, f(Fpr::XMM8))];
    let got = emit(&[I, F], InstKind::BitCastI64ToF64(v(0)), &homes);
    check(
        &got,
        &[movq_xr(Xmm::Xmm8, X::R12)],
        &[0x66, 0x4D, 0x0F, 0x6E, 0xC4],
    );
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::R10))];
    let got = emit(&[Type::Bool, I], InstKind::ZExtBoolToI64(v(0)), &homes);
    check(
        &got,
        &[mov32_rr(X::R10, X::Rdi), and32_ri(X::R10, 1)],
        &[0x41, 0x89, 0xFA, 0x41, 0x83, 0xE2, 0x01],
    );
    let homes = [(0, Reg::SpillGpr(8)), (1, g(Gpr::R15))];
    let got = emit(&[Type::I32, I], InstKind::ZExtI32ToI64(v(0)), &homes);
    check(
        &got,
        &[mov32_rm(X::R15, at(X::Rsp, 8))],
        &[0x44, 0x8B, 0x7C, 0x24, 0x08],
    );
}

#[test]
fn an_integer_converts_to_f64_from_a_zeroed_register() {
    let homes = [(0, g(Gpr::R8)), (1, f(Fpr::XMM9))];
    let got = emit(&[I, F], InstKind::SiToFp(v(0)), &homes);
    let want = [
        xorpd_xx(Xmm::Xmm9, Xmm::Xmm9),
        cvtsi2sd_xr(Xmm::Xmm9, X::R8),
    ];
    check(
        &got,
        &want,
        &[0x66, 0x45, 0x0F, 0x57, 0xC9, 0xF2, 0x4D, 0x0F, 0x2A, 0xC8],
    );
}

#[test]
fn f64_to_i64_saturates_and_maps_nan_to_zero() {
    let homes = [(0, f(Fpr::XMM1)), (1, g(Gpr::R10))];
    let got = emit(&[F, I], InstKind::FpToSi(v(0)), &homes);
    let fix = [
        movq_rx(X::Rdx, Xmm::Xmm1),
        sar_ri(X::Rdx, 63),
        not_r(X::Rdx),
        xor_rr(X::R10, X::Rdx),
        xor32_rr(X::Rcx, X::Rcx),
        ucomisd_xx(Xmm::Xmm1, Xmm::Xmm1),
        cmovcc_rr(Cond::P, X::R10, X::Rcx),
    ];
    let mut want = vec![
        cvttsd2si_rx(X::R10, Xmm::Xmm1),
        cmp_ri(X::R10, 1),
        jcc_rel8(Cond::No, bytes(&fix).len() as i8),
    ];
    want.extend(fix);
    check(
        &got,
        &want,
        &[
            0xF2, 0x4C, 0x0F, 0x2C, 0xD1, 0x49, 0x83, 0xFA, 0x01, 0x71, 0x19, 0x66, 0x48, 0x0F,
            0x7E, 0xCA, 0x48, 0xC1, 0xFA, 0x3F, 0x48, 0xF7, 0xD2, 0x49, 0x31, 0xD2, 0x31, 0xC9,
            0x66, 0x0F, 0x2E, 0xC9, 0x4C, 0x0F, 0x4A, 0xD1,
        ],
    );
}

#[test]
fn f64_to_int32_wraps_past_the_truncation_range() {
    let homes = [(0, f(Fpr::XMM2)), (1, g(Gpr::R9))];
    let got = emit(&[F, I], InstKind::FpToInt32(v(0)), &homes);
    let len = |i: &[Insn]| bytes(i).len() as i8;
    let neg = [neg32_r(X::R9)];
    let shifted = [
        mov_rr(X::Rdx, X::Rax),
        shl_rcl(X::Rax),
        mov32_rr(X::R9, X::Rax),
        test_rr(X::Rdx, X::Rdx),
    ];
    let large = [
        movq_rx(X::Rax, Xmm::Xmm2),
        mov_rr(X::Rcx, X::Rax),
        shr_ri(X::Rcx, 52),
        and32_ri(X::Rcx, 0x7FF),
        sub32_ri(X::Rcx, 1075),
        xor32_rr(X::R9, X::R9),
        cmp32_ri(X::Rcx, 31),
    ];
    let shifted_len = len(&shifted) + 2 + len(&neg);
    let large_len = len(&large) + 2 + shifted_len;
    let mut want = vec![
        cvttsd2si_rx(X::R9, Xmm::Xmm2),
        cmp_ri(X::R9, 1),
        jcc_rel8(Cond::No, large_len),
    ];
    want.extend(large);
    want.push(jcc_rel8(Cond::A, shifted_len));
    want.extend(shifted);
    want.push(jcc_rel8(Cond::Ns, len(&neg)));
    want.extend(neg);
    want.push(movsxd_rr(X::R9, X::R9));
    check(
        &got,
        &want,
        &[
            0xF2, 0x4C, 0x0F, 0x2C, 0xCA, 0x49, 0x83, 0xF9, 0x01, 0x71, 0x31, 0x66, 0x48, 0x0F,
            0x7E, 0xD0, 0x48, 0x89, 0xC1, 0x48, 0xC1, 0xE9, 0x34, 0x81, 0xE1, 0xFF, 0x07, 0x00,
            0x00, 0x81, 0xE9, 0x33, 0x04, 0x00, 0x00, 0x45, 0x31, 0xC9, 0x83, 0xF9, 0x1F, 0x77,
            0x11, 0x48, 0x89, 0xC2, 0x48, 0xD3, 0xE0, 0x41, 0x89, 0xC1, 0x48, 0x85, 0xD2, 0x79,
            0x03, 0x41, 0xF7, 0xD9, 0x4D, 0x63, 0xC9,
        ],
    );
}
