//! Call arguments whose class differs from their lane's, and doubles
//! past the xmm lanes, checked against the encoder and against GNU as
//! (`as --64`, Intel syntax) bytes written out literally.

use torajs_core::ssa::{FuncId, InstKind, Operand};
use torajs_x86::{
    Cond, Gpr as X, Insn, Mem, Xmm, call_rel32, cmovcc_rr, cmp_ri, cvtsi2sd_xr, cvttsd2si_rx,
    jcc_rel8, mov_mr, mov32_ri, movabs, movapd_xx, movq_rx, movq_xr, movsd_mx, movsd_xm, not_r,
    sar_ri, ucomisd_xx, xor_rr, xor32_rr, xorpd_xx,
};

use super::call_tests::{F, I, g, len, site, v, x};
use super::tests::check;
use crate::reg::{Fpr, Gpr, Reg};

/// `cvttsd2si dst, src` saturating, NaN to 0, through `t`.
fn trunc_sat(dst: X, src: Xmm, t: X) -> Vec<Insn> {
    let fix = [
        movq_rx(t, src),
        sar_ri(t, 63),
        not_r(t),
        xor_rr(dst, t),
        xor32_rr(t, t),
        ucomisd_xx(src, src),
        cmovcc_rr(Cond::P, dst, t),
    ];
    let mut out = vec![
        cvttsd2si_rx(dst, src),
        cmp_ri(dst, 1),
        jcc_rel8(Cond::No, len(&fix) as i8),
    ];
    out.extend(fix);
    out
}

fn at(d: i32) -> Mem {
    Mem::base_disp(X::Rsp, d)
}

#[test]
fn a_double_into_an_integer_stack_slot_truncates_through_rcx() {
    // f0(1, ..., 6, v0, v1) over seven-plus i64 parameters, with the
    // doubles v0 in xmm9 and v1 spilled at [rsp + 24]
    let homes = [(0, x(Fpr::XMM9)), (1, Reg::SpillFpr(24))];
    let mut args: Vec<Operand> = (1..=6).map(Operand::ConstI64).collect();
    args.extend([v(0), v(1)]);
    let kind = InstKind::Call(torajs_core::ssa::CallTarget::post_settle(FuncId(0)), args);
    let (got, _) = site(&[F, F], (kind, false), &homes, &[], &[vec![I; 8]]);
    let mut want = trunc_sat(X::Rax, Xmm::Xmm9, X::Rcx);
    want.push(mov_mr(at(0), X::Rax));
    want.push(movsd_xm(Xmm::Xmm13, at(24)));
    want.extend(trunc_sat(X::Rax, Xmm::Xmm13, X::Rcx));
    want.push(mov_mr(at(8), X::Rax));
    let lanes = [X::Rdi, X::Rsi, X::Rdx, X::Rcx, X::R8, X::R9];
    want.extend((1..=6).zip(lanes).map(|(c, r)| mov32_ri(r, c)));
    want.push(call_rel32());
    check(
        &got,
        &want,
        &[
            0xF2, 0x49, 0x0F, 0x2C, 0xC1, 0x48, 0x83, 0xF8, 0x01, 0x71, 0x1A, 0x66, 0x4C, 0x0F,
            0x7E, 0xC9, 0x48, 0xC1, 0xF9, 0x3F, 0x48, 0xF7, 0xD1, 0x48, 0x31, 0xC8, 0x31, 0xC9,
            0x66, 0x45, 0x0F, 0x2E, 0xC9, 0x48, 0x0F, 0x4A, 0xC1, 0x48, 0x89, 0x04, 0x24, 0xF2,
            0x44, 0x0F, 0x10, 0x6C, 0x24, 0x18, 0xF2, 0x49, 0x0F, 0x2C, 0xC5, 0x48, 0x83, 0xF8,
            0x01, 0x71, 0x1A, 0x66, 0x4C, 0x0F, 0x7E, 0xE9, 0x48, 0xC1, 0xF9, 0x3F, 0x48, 0xF7,
            0xD1, 0x48, 0x31, 0xC8, 0x31, 0xC9, 0x66, 0x45, 0x0F, 0x2E, 0xED, 0x48, 0x0F, 0x4A,
            0xC1, 0x48, 0x89, 0x44, 0x24, 0x08, 0xBF, 0x01, 0x00, 0x00, 0x00, 0xBE, 0x02, 0x00,
            0x00, 0x00, 0xBA, 0x03, 0x00, 0x00, 0x00, 0xB9, 0x04, 0x00, 0x00, 0x00, 0x41, 0xB8,
            0x05, 0x00, 0x00, 0x00, 0x41, 0xB9, 0x06, 0x00, 0x00, 0x00, 0xE8, 0xFC, 0xFF, 0xFF,
            0xFF,
        ],
    );
}

#[test]
fn a_cycle_through_both_classes_parks_one_double() {
    // f0(i64, f64, i64, f64) called as f0(v0, v1, v2, v3) with the
    // doubles v0 in xmm1, v2 in xmm0 and the integers v1 in rdi, v3 in
    // rsi: rdi <- xmm1 <- rsi <- xmm0 <- rdi, each move converting
    let homes = [
        (0, x(Fpr::XMM1)),
        (1, g(Gpr::RDI)),
        (2, x(Fpr::XMM0)),
        (3, g(Gpr::RSI)),
    ];
    let kind = InstKind::Call(
        torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
        vec![v(0), v(1), v(2), v(3)],
    );
    let sigs = [vec![I, F, I, F]];
    let (got, _) = site(&[F, I, F, I], (kind, false), &homes, &[], &sigs);
    let mut want = vec![
        movapd_xx(Xmm::Xmm15, Xmm::Xmm0),
        xorpd_xx(Xmm::Xmm0, Xmm::Xmm0),
        cvtsi2sd_xr(Xmm::Xmm0, X::Rdi),
    ];
    want.extend(trunc_sat(X::Rdi, Xmm::Xmm1, X::Rax));
    want.extend([
        xorpd_xx(Xmm::Xmm1, Xmm::Xmm1),
        cvtsi2sd_xr(Xmm::Xmm1, X::Rsi),
    ]);
    want.extend(trunc_sat(X::Rsi, Xmm::Xmm15, X::Rax));
    want.push(call_rel32());
    check(
        &got,
        &want,
        &[
            0x66, 0x44, 0x0F, 0x28, 0xF8, 0x66, 0x0F, 0x57, 0xC0, 0xF2, 0x48, 0x0F, 0x2A, 0xC7,
            0xF2, 0x48, 0x0F, 0x2C, 0xF9, 0x48, 0x83, 0xFF, 0x01, 0x71, 0x19, 0x66, 0x48, 0x0F,
            0x7E, 0xC8, 0x48, 0xC1, 0xF8, 0x3F, 0x48, 0xF7, 0xD0, 0x48, 0x31, 0xC7, 0x31, 0xC0,
            0x66, 0x0F, 0x2E, 0xC9, 0x48, 0x0F, 0x4A, 0xF8, 0x66, 0x0F, 0x57, 0xC9, 0xF2, 0x48,
            0x0F, 0x2A, 0xCE, 0xF2, 0x49, 0x0F, 0x2C, 0xF7, 0x48, 0x83, 0xFE, 0x01, 0x71, 0x1A,
            0x66, 0x4C, 0x0F, 0x7E, 0xF8, 0x48, 0xC1, 0xF8, 0x3F, 0x48, 0xF7, 0xD0, 0x48, 0x31,
            0xC6, 0x31, 0xC0, 0x66, 0x45, 0x0F, 0x2E, 0xFF, 0x48, 0x0F, 0x4A, 0xF0, 0xE8, 0xFC,
            0xFF, 0xFF, 0xFF,
        ],
    );
}

#[test]
fn doubles_past_the_xmm_lanes_go_to_the_outgoing_slots() {
    // f0 over eleven f64 parameters, called with v0..v7 already in
    // xmm0..xmm7, the double v8 in xmm9, the integer v9 in rsi and 3
    let mut homes: Vec<(u32, Reg)> = (0..8).map(|i| (i, x(Fpr::new(i as u8)))).collect();
    homes.extend([(8, x(Fpr::XMM9)), (9, g(Gpr::RSI))]);
    let mut args: Vec<Operand> = (0..10).map(v).collect();
    args.push(Operand::ConstI64(3));
    let kind = InstKind::Call(torajs_core::ssa::CallTarget::post_settle(FuncId(0)), args);
    let mut types = vec![F; 9];
    types.push(I);
    let (got, _) = site(&types, (kind, false), &homes, &[], &[vec![F; 11]]);
    let want = [
        movsd_mx(at(0), Xmm::Xmm9),
        xorpd_xx(Xmm::Xmm13, Xmm::Xmm13),
        cvtsi2sd_xr(Xmm::Xmm13, X::Rsi),
        movsd_mx(at(8), Xmm::Xmm13),
        movabs(X::Rax, 3.0f64.to_bits()),
        movq_xr(Xmm::Xmm13, X::Rax),
        movsd_mx(at(16), Xmm::Xmm13),
        call_rel32(),
    ];
    check(
        &got,
        &want,
        &[
            0xF2, 0x44, 0x0F, 0x11, 0x0C, 0x24, 0x66, 0x45, 0x0F, 0x57, 0xED, 0xF2, 0x4C, 0x0F,
            0x2A, 0xEE, 0xF2, 0x44, 0x0F, 0x11, 0x6C, 0x24, 0x08, 0x48, 0xB8, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x08, 0x40, 0x66, 0x4C, 0x0F, 0x6E, 0xE8, 0xF2, 0x44, 0x0F, 0x11,
            0x6C, 0x24, 0x10, 0xE8, 0xFC, 0xFF, 0xFF, 0xFF,
        ],
    );
}
