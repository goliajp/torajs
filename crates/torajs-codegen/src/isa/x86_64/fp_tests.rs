//! f64 arithmetic, checked against the encoder and against GNU as
//! (`as --64`, Intel syntax) bytes written out literally.

use torajs_core::ssa::{BinOp, InstKind, Operand, Type};
use torajs_x86::{
    Gpr as X, Mem, Xmm, addsd_xx, divsd_xx, movabs, movapd_xx, movq_xr, movsd_mx, movsd_xm,
    mulsd_xx, subsd_xm, xorpd_xx,
};

use super::tests::{check, one};
use crate::reg::{Fpr, Reg};

const F: Type = Type::F64;

fn f(r: Fpr) -> Reg {
    Reg::Fpr(r)
}

fn v(i: u32) -> Operand {
    Operand::Value(torajs_core::ssa::ValueId(i))
}

fn sp(d: i32) -> Mem {
    Mem::base_disp(X::Rsp, d)
}

fn fbin(op: BinOp, a: Operand, b: Operand, homes: &[(u32, Reg)]) -> Vec<u8> {
    one(&[F, F, F], InstKind::BinOp(op, a, b), homes, &[]).expect("covered")
}

#[test]
fn f64_arithmetic() {
    let homes = [(0, f(Fpr::XMM0)), (1, f(Fpr::XMM1)), (2, f(Fpr::XMM8))];
    let got = fbin(BinOp::FAdd, v(0), v(1), &homes);
    let want = [
        movapd_xx(Xmm::Xmm8, Xmm::Xmm0),
        addsd_xx(Xmm::Xmm8, Xmm::Xmm1),
    ];
    check(
        &got,
        &want,
        &[0x66, 0x44, 0x0F, 0x28, 0xC0, 0xF2, 0x44, 0x0F, 0x58, 0xC1],
    );
    let homes = [(0, f(Fpr::XMM3)), (2, f(Fpr::XMM10))];
    let got = fbin(BinOp::FDiv, v(0), Operand::ConstF64(2.0), &homes);
    let want = [
        movabs(X::Rcx, 2.0f64.to_bits()),
        movq_xr(Xmm::Xmm14, X::Rcx),
        movapd_xx(Xmm::Xmm10, Xmm::Xmm3),
        divsd_xx(Xmm::Xmm10, Xmm::Xmm14),
    ];
    check(
        &got,
        &want,
        &[
            0x48, 0xB9, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x40, 0x66, 0x4C, 0x0F, 0x6E,
            0xF1, 0x66, 0x44, 0x0F, 0x28, 0xD3, 0xF2, 0x45, 0x0F, 0x5E, 0xD6,
        ],
    );
    let homes = [
        (0, Reg::SpillFpr(8)),
        (1, Reg::SpillFpr(16)),
        (2, Reg::SpillFpr(24)),
    ];
    let got = fbin(BinOp::FSub, v(0), v(1), &homes);
    let want = [
        movsd_xm(Xmm::Xmm13, sp(8)),
        movapd_xx(Xmm::Xmm15, Xmm::Xmm13),
        subsd_xm(Xmm::Xmm15, sp(16)),
        movsd_mx(sp(24), Xmm::Xmm15),
    ];
    check(
        &got,
        &want,
        &[
            0xF2, 0x44, 0x0F, 0x10, 0x6C, 0x24, 0x08, 0x66, 0x45, 0x0F, 0x28, 0xFD, 0xF2, 0x44,
            0x0F, 0x5C, 0x7C, 0x24, 0x10, 0xF2, 0x44, 0x0F, 0x11, 0x7C, 0x24, 0x18,
        ],
    );
    let homes = [(0, f(Fpr::XMM7)), (2, f(Fpr::XMM1))];
    let got = fbin(BinOp::FMul, Operand::ConstF64(0.0), v(0), &homes);
    let want = [
        xorpd_xx(Xmm::Xmm13, Xmm::Xmm13),
        movapd_xx(Xmm::Xmm1, Xmm::Xmm13),
        mulsd_xx(Xmm::Xmm1, Xmm::Xmm7),
    ];
    check(
        &got,
        &want,
        &[
            0x66, 0x45, 0x0F, 0x57, 0xED, 0x66, 0x41, 0x0F, 0x28, 0xCD, 0xF2, 0x0F, 0x59, 0xCF,
        ],
    );
}
