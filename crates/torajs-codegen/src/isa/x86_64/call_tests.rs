//! Calls, checked against the encoder and against GNU as (`as --64`,
//! Intel syntax) bytes written out literally. A direct call's rel32
//! field holds -4, which as gives `call .+1`.

use torajs_core::ssa::{FuncId, Function, Inst, InstKind, Operand, Type, ValueId, ValueInfo};
use torajs_x86::{
    Cond, Gpr as X, Insn, Mem, Xmm, call_rel32, cmovcc_rr, cmp_ri, cvtsi2sd_xr, cvttsd2si_rx,
    jcc_rel8, mov_mi32, mov_mr, mov_rm, mov_rr, mov32_ri, movapd_xx, movq_rx, movsd_mx, movsd_xm,
    not_r, sar_ri, ucomisd_xx, xchg_rr, xor_rr, xor32_rr, xorpd_xx,
};

use super::X86_64;
use super::tests::check;
use crate::reg::{Fpr, Gpr, Reg};
use crate::regalloc::Assignment;
use crate::reloc::{CallTarget, Reloc, RelocKind};

pub(super) const I: Type = Type::I64;
pub(super) const F: Type = Type::F64;

pub(super) fn g(r: Gpr) -> Reg {
    Reg::Gpr(r)
}

pub(super) fn x(r: Fpr) -> Reg {
    Reg::Fpr(r)
}

pub(super) fn v(i: u32) -> Operand {
    Operand::Value(ValueId(i))
}

/// A call `kind` at slot 0 over values typed `types`, the last its
/// result when `result`, under `homes`, with `saves` around it and the
/// callees' parameter types `sigs`.
pub(super) fn site(
    types: &[Type],
    (kind, result): (InstKind, bool),
    homes: &[(u32, Reg)],
    saves: &[(Reg, u32)],
    sigs: &[Vec<Type>],
) -> (Vec<u8>, Vec<Reloc>) {
    let mut f = Function::new("f", Type::Void);
    f.values = (types.iter())
        .map(|&ty| ValueInfo { ty, name: None })
        .collect();
    let mut alloc = Assignment::from_parts(
        homes.iter().copied().collect(),
        Default::default(),
        0,
        0,
        true,
    );
    alloc.call_saves.insert(0, saves.to_vec());
    let inst = Inst {
        result: result.then(|| ValueId(types.len() as u32 - 1)),
        kind,
        origin: None,
    };
    let (mut code, mut relocs) = (Vec::new(), Vec::new());
    let sink = (&mut code, &mut relocs);
    let sigs: crate::compile::ParamTypes = sigs.iter().cloned().collect();
    let covered = super::call::emit::<X86_64>(sink, &f, &inst, &alloc, (&sigs, &[]), 0);
    assert!(covered);
    (code, relocs)
}

pub(super) fn call_site(at: u32, target: CallTarget) -> Reloc {
    Reloc {
        byte_offset: at,
        kind: RelocKind::CallSite { target },
    }
}

/// `relocs` is the one relocation `want`.
pub(super) fn same(relocs: &[Reloc], want: Reloc) {
    assert_eq!(format!("{relocs:?}"), format!("{:?}", [want]));
}

pub(super) fn len(insns: &[Insn]) -> u32 {
    insns.iter().map(|i| i.len() as u32).sum()
}

#[test]
fn swapped_arguments_are_exchanged() {
    // v2 = f0(v1, v0)
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::RSI)), (2, g(Gpr::R10))];
    let kind = InstKind::Call(
        torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
        vec![v(1), v(0)],
    );
    let (got, relocs) = site(&[I, I, I], (kind, true), &homes, &[], &[]);
    let head = [xchg_rr(X::Rdi, X::Rsi)];
    let mut want = head.to_vec();
    want.extend([call_rel32(), mov_rr(X::R10, X::Rax)]);
    check(
        &got,
        &want,
        &[
            0x48, 0x87, 0xF7, 0xE8, 0xFC, 0xFF, 0xFF, 0xFF, 0x49, 0x89, 0xC2,
        ],
    );
    let at = len(&head) + 1;
    same(&relocs, call_site(at, CallTarget::Func(FuncId(0))));
}

#[test]
fn a_three_register_cycle_takes_two_exchanges() {
    // f0(v1, v2, 3, 4, v0) with v0..v2 in rdi, rsi, r8
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::RSI)), (2, g(Gpr::R8))];
    let (c3, c4) = (Operand::ConstI64(3), Operand::ConstI64(4));
    let kind = InstKind::Call(
        torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
        vec![v(1), v(2), c3, c4, v(0)],
    );
    let (got, _) = site(&[I, I, I], (kind, false), &homes, &[], &[]);
    let want = [
        mov32_ri(X::Rdx, 3),
        mov32_ri(X::Rcx, 4),
        xchg_rr(X::Rdi, X::Rsi),
        xchg_rr(X::Rsi, X::R8),
        call_rel32(),
    ];
    check(
        &got,
        &want,
        &[
            0xBA, 0x03, 0x00, 0x00, 0x00, 0xB9, 0x04, 0x00, 0x00, 0x00, 0x48, 0x87, 0xF7, 0x4C,
            0x87, 0xC6, 0xE8, 0xFC, 0xFF, 0xFF, 0xFF,
        ],
    );
}

#[test]
fn registers_live_across_the_call_are_saved_and_reloaded() {
    let homes = [(0, g(Gpr::R9)), (1, x(Fpr::XMM8)), (2, g(Gpr::R10))];
    let saves = [(g(Gpr::R9), 8), (x(Fpr::XMM8), 16)];
    let kind = InstKind::Call(
        torajs_core::ssa::CallTarget::post_settle(FuncId(3)),
        Vec::new(),
    );
    let (got, _) = site(&[I, F, I], (kind, true), &homes, &saves, &[]);
    let at = |d| Mem::base_disp(X::Rsp, d);
    let want = [
        mov_mr(at(8), X::R9),
        movsd_mx(at(16), Xmm::Xmm8),
        call_rel32(),
        mov_rr(X::R10, X::Rax),
        mov_rm(X::R9, at(8)),
        movsd_xm(Xmm::Xmm8, at(16)),
    ];
    check(
        &got,
        &want,
        &[
            0x4C, 0x89, 0x4C, 0x24, 0x08, 0xF2, 0x44, 0x0F, 0x11, 0x44, 0x24, 0x10, 0xE8, 0xFC,
            0xFF, 0xFF, 0xFF, 0x49, 0x89, 0xC2, 0x4C, 0x8B, 0x4C, 0x24, 0x08, 0xF2, 0x44, 0x0F,
            0x10, 0x44, 0x24, 0x10,
        ],
    );
}

#[test]
fn a_result_in_a_saved_register_is_not_reloaded_over() {
    let homes = [(0, g(Gpr::R9))];
    let saves = [(g(Gpr::R9), 8)];
    let kind = InstKind::Call(
        torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
        Vec::new(),
    );
    let (got, _) = site(&[I], (kind, true), &homes, &saves, &[]);
    check(
        &got,
        &[call_rel32(), mov_rr(X::R9, X::Rax)],
        &[0xE8, 0xFC, 0xFF, 0xFF, 0xFF, 0x49, 0x89, 0xC1],
    );
}

/// `cvttsd2si dst, src` saturating, NaN to 0, through rax.
fn trunc_sat(dst: X, src: Xmm) -> Vec<Insn> {
    let fix = [
        movq_rx(X::Rax, src),
        sar_ri(X::Rax, 63),
        not_r(X::Rax),
        xor_rr(dst, X::Rax),
        xor32_rr(X::Rax, X::Rax),
        ucomisd_xx(src, src),
        cmovcc_rr(Cond::P, dst, X::Rax),
    ];
    let mut out = vec![
        cvttsd2si_rx(dst, src),
        cmp_ri(dst, 1),
        jcc_rel8(Cond::No, len(&fix) as i8),
    ];
    out.extend(fix);
    out
}

#[test]
fn an_argument_converts_to_its_parameter_class() {
    // f0(i64, f64) called as f0(v0: f64 in xmm1, v1: i64 in rdi)
    let homes = [(0, x(Fpr::XMM1)), (1, g(Gpr::RDI))];
    let kind = InstKind::Call(
        torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
        vec![v(0), v(1)],
    );
    let sigs = [vec![I, F]];
    let (got, _) = site(&[F, I], (kind, false), &homes, &[], &sigs);
    // xmm0 first: rdi is still read
    let mut want = vec![
        xorpd_xx(Xmm::Xmm0, Xmm::Xmm0),
        cvtsi2sd_xr(Xmm::Xmm0, X::Rdi),
    ];
    want.extend(trunc_sat(X::Rdi, Xmm::Xmm1));
    want.push(call_rel32());
    check(
        &got,
        &want,
        &[
            0x66, 0x0F, 0x57, 0xC0, 0xF2, 0x48, 0x0F, 0x2A, 0xC7, 0xF2, 0x48, 0x0F, 0x2C, 0xF9,
            0x48, 0x83, 0xFF, 0x01, 0x71, 0x19, 0x66, 0x48, 0x0F, 0x7E, 0xC8, 0x48, 0xC1, 0xF8,
            0x3F, 0x48, 0xF7, 0xD0, 0x48, 0x31, 0xC7, 0x31, 0xC0, 0x66, 0x0F, 0x2E, 0xC9, 0x48,
            0x0F, 0x4A, 0xF8, 0xE8, 0xFC, 0xFF, 0xFF, 0xFF,
        ],
    );
}

#[test]
fn a_constant_converts_at_compile_time() {
    let kind = InstKind::Call(
        torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
        vec![Operand::ConstF64(-2.75), Operand::ConstI64(3)],
    );
    let (got, _) = site(&[], (kind, false), &[], &[], &[vec![I, F]]);
    let want = [
        torajs_x86::mov_ri32(X::Rdi, -2),
        torajs_x86::movabs(X::Rax, 3.0f64.to_bits()),
        torajs_x86::movq_xr(Xmm::Xmm0, X::Rax),
        call_rel32(),
    ];
    check(
        &got,
        &want,
        &[
            0x48, 0xC7, 0xC7, 0xFE, 0xFF, 0xFF, 0xFF, 0x48, 0xB8, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x08, 0x40, 0x66, 0x48, 0x0F, 0x6E, 0xC0, 0xE8, 0xFC, 0xFF, 0xFF, 0xFF,
        ],
    );
}

#[test]
fn arguments_past_the_registers_go_to_the_outgoing_slots() {
    let args = (1..=8).map(Operand::ConstI64).collect();
    let kind = InstKind::Call(torajs_core::ssa::CallTarget::post_settle(FuncId(0)), args);
    let (got, _) = site(&[], (kind, false), &[], &[], &[]);
    let at = |d| Mem::base_disp(X::Rsp, d);
    let want = [
        mov_mi32(at(0), 7),
        mov_mi32(at(8), 8),
        mov32_ri(X::Rdi, 1),
        mov32_ri(X::Rsi, 2),
        mov32_ri(X::Rdx, 3),
        mov32_ri(X::Rcx, 4),
        mov32_ri(X::R8, 5),
        mov32_ri(X::R9, 6),
        call_rel32(),
    ];
    check(
        &got,
        &want,
        &[
            0x48, 0xC7, 0x04, 0x24, 0x07, 0x00, 0x00, 0x00, 0x48, 0xC7, 0x44, 0x24, 0x08, 0x08,
            0x00, 0x00, 0x00, 0xBF, 0x01, 0x00, 0x00, 0x00, 0xBE, 0x02, 0x00, 0x00, 0x00, 0xBA,
            0x03, 0x00, 0x00, 0x00, 0xB9, 0x04, 0x00, 0x00, 0x00, 0x41, 0xB8, 0x05, 0x00, 0x00,
            0x00, 0x41, 0xB9, 0x06, 0x00, 0x00, 0x00, 0xE8, 0xFC, 0xFF, 0xFF, 0xFF,
        ],
    );
}

#[test]
fn a_double_cycle_parks_in_xmm15() {
    // f0(0.0, v0, v1) with v0 in xmm2, v1 in xmm1
    let homes = [(0, x(Fpr::XMM2)), (1, x(Fpr::XMM1))];
    let args = vec![Operand::ConstF64(0.0), v(0), v(1)];
    let kind = InstKind::Call(torajs_core::ssa::CallTarget::post_settle(FuncId(0)), args);
    let (got, _) = site(&[F, F], (kind, false), &homes, &[], &[]);
    let want = [
        xorpd_xx(Xmm::Xmm0, Xmm::Xmm0),
        movapd_xx(Xmm::Xmm15, Xmm::Xmm1),
        movapd_xx(Xmm::Xmm1, Xmm::Xmm2),
        movapd_xx(Xmm::Xmm2, Xmm::Xmm15),
        call_rel32(),
    ];
    check(
        &got,
        &want,
        &[
            0x66, 0x0F, 0x57, 0xC0, 0x66, 0x44, 0x0F, 0x28, 0xF9, 0x66, 0x0F, 0x28, 0xCA, 0x66,
            0x41, 0x0F, 0x28, 0xD7, 0xE8, 0xFC, 0xFF, 0xFF, 0xFF,
        ],
    );
}
