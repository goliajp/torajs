//! Compares and selects, checked against the encoder and against GNU
//! as (`as --64`, Intel syntax) bytes written out literally.

use torajs_core::ssa::{FPred, IPred, InstKind, Operand, Type};
use torajs_x86::{
    Cond, Gpr as X, Mem, Xmm, and32_rr, cmovcc_rr, cmp_rm, cmp_rr, cmp32_ri, jcc_rel8, movapd_xx,
    or32_rr, setcc8_r, test_rr, ucomisd_xm, ucomisd_xx, xor32_rr, xorpd_xx,
};

use super::tests::{check, one};
use crate::reg::{Fpr, Gpr, Reg};

const I: Type = Type::I64;
const F: Type = Type::F64;
const B: Type = Type::Bool;

fn g(r: Gpr) -> Reg {
    Reg::Gpr(r)
}

fn f(r: Fpr) -> Reg {
    Reg::Fpr(r)
}

fn v(i: u32) -> Operand {
    Operand::Value(torajs_core::ssa::ValueId(i))
}

fn sp(d: i32) -> Mem {
    Mem::base_disp(X::Rsp, d)
}

fn icmp(p: IPred, a: Operand, b: Operand, homes: &[(u32, Reg)]) -> Vec<u8> {
    one(&[I, I, B], InstKind::ICmp(p, a, b), homes, &[]).expect("covered")
}

fn fcmp(p: FPred, a: Operand, b: Operand, homes: &[(u32, Reg)]) -> Vec<u8> {
    one(&[F, F, B], InstKind::FCmp(p, a, b), homes, &[]).expect("covered")
}

#[test]
fn an_integer_compare_zeroes_its_result_before_setcc() {
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::R8)), (2, g(Gpr::RSI))];
    let got = icmp(IPred::Slt, v(0), v(1), &homes);
    let want = [
        xor32_rr(X::Rsi, X::Rsi),
        cmp_rr(X::Rdi, X::R8),
        setcc8_r(Cond::L, X::Rsi),
    ];
    check(
        &got,
        &want,
        &[0x31, 0xF6, 0x4C, 0x39, 0xC7, 0x40, 0x0F, 0x9C, 0xC6],
    );
    let homes = [(0, g(Gpr::R9)), (2, g(Gpr::R10))];
    let got = icmp(IPred::Eq, v(0), Operand::ConstPtrNull, &homes);
    let want = [
        xor32_rr(X::R10, X::R10),
        test_rr(X::R9, X::R9),
        setcc8_r(Cond::E, X::R10),
    ];
    check(
        &got,
        &want,
        &[0x45, 0x31, 0xD2, 0x4D, 0x85, 0xC9, 0x41, 0x0F, 0x94, 0xC2],
    );
}

#[test]
fn an_i32_constant_compares_the_low_half() {
    let homes = [(0, g(Gpr::RDI)), (2, g(Gpr::R10))];
    let got = icmp(IPred::Ult, v(0), Operand::ConstI32(-3), &homes);
    let want = [
        xor32_rr(X::R10, X::R10),
        cmp32_ri(X::Rdi, -3),
        setcc8_r(Cond::B, X::R10),
    ];
    check(
        &got,
        &want,
        &[0x45, 0x31, 0xD2, 0x83, 0xFF, 0xFD, 0x41, 0x0F, 0x92, 0xC2],
    );
}

#[test]
fn a_spilled_compare_operand_is_read_in_place() {
    let homes = [
        (0, g(Gpr::RDI)),
        (1, Reg::SpillGpr(8)),
        (2, Reg::SpillGpr(16)),
    ];
    let got = icmp(IPred::Sge, v(0), v(1), &homes);
    let want = [
        xor32_rr(X::R11, X::R11),
        cmp_rm(X::Rdi, sp(8)),
        setcc8_r(Cond::Ge, X::R11),
        torajs_x86::mov_mr(sp(16), X::R11),
    ];
    check(
        &got,
        &want,
        &[
            0x45, 0x31, 0xDB, 0x48, 0x3B, 0x7C, 0x24, 0x08, 0x41, 0x0F, 0x9D, 0xC3, 0x4C, 0x89,
            0x5C, 0x24, 0x10,
        ],
    );
}

#[test]
fn ordered_float_compares_read_above() {
    let homes = [(0, f(Fpr::XMM0)), (1, f(Fpr::XMM1)), (2, g(Gpr::R10))];
    let got = fcmp(FPred::Olt, v(0), v(1), &homes);
    let want = [
        xor32_rr(X::R10, X::R10),
        ucomisd_xx(Xmm::Xmm1, Xmm::Xmm0),
        setcc8_r(Cond::A, X::R10),
    ];
    check(
        &got,
        &want,
        &[
            0x45, 0x31, 0xD2, 0x66, 0x0F, 0x2E, 0xC8, 0x41, 0x0F, 0x97, 0xC2,
        ],
    );
    let homes = [(0, f(Fpr::XMM3)), (1, f(Fpr::XMM4)), (2, g(Gpr::R8))];
    let got = fcmp(FPred::Oge, v(0), v(1), &homes);
    let want = [
        xor32_rr(X::R8, X::R8),
        ucomisd_xx(Xmm::Xmm3, Xmm::Xmm4),
        setcc8_r(Cond::Ae, X::R8),
    ];
    check(
        &got,
        &want,
        &[
            0x45, 0x31, 0xC0, 0x66, 0x0F, 0x2E, 0xDC, 0x41, 0x0F, 0x93, 0xC0,
        ],
    );
    let homes = [(0, f(Fpr::XMM0)), (2, g(Gpr::R10))];
    let got = fcmp(FPred::One, v(0), Operand::ConstF64(0.0), &homes);
    let want = [
        xorpd_xx(Xmm::Xmm14, Xmm::Xmm14),
        xor32_rr(X::R10, X::R10),
        ucomisd_xx(Xmm::Xmm0, Xmm::Xmm14),
        setcc8_r(Cond::Ne, X::R10),
    ];
    check(
        &got,
        &want,
        &[
            0x66, 0x45, 0x0F, 0x57, 0xF6, 0x45, 0x31, 0xD2, 0x66, 0x41, 0x0F, 0x2E, 0xC6, 0x41,
            0x0F, 0x95, 0xC2,
        ],
    );
}

#[test]
fn float_equality_also_reads_parity() {
    let homes = [(0, f(Fpr::XMM2)), (1, f(Fpr::XMM9)), (2, g(Gpr::RDI))];
    let got = fcmp(FPred::Oeq, v(0), v(1), &homes);
    let want = [
        xor32_rr(X::Rdi, X::Rdi),
        xor32_rr(X::Rdx, X::Rdx),
        ucomisd_xx(Xmm::Xmm2, Xmm::Xmm9),
        setcc8_r(Cond::E, X::Rdi),
        setcc8_r(Cond::Np, X::Rdx),
        and32_rr(X::Rdi, X::Rdx),
    ];
    check(
        &got,
        &want,
        &[
            0x31, 0xFF, 0x31, 0xD2, 0x66, 0x41, 0x0F, 0x2E, 0xD1, 0x40, 0x0F, 0x94, 0xC7, 0x0F,
            0x9B, 0xC2, 0x21, 0xD7,
        ],
    );
    let homes = [(0, f(Fpr::XMM8)), (1, Reg::SpillFpr(8)), (2, g(Gpr::R10))];
    let got = fcmp(FPred::Une, v(0), v(1), &homes);
    let want = [
        xor32_rr(X::R10, X::R10),
        xor32_rr(X::Rdx, X::Rdx),
        ucomisd_xm(Xmm::Xmm8, sp(8)),
        setcc8_r(Cond::Ne, X::R10),
        setcc8_r(Cond::P, X::Rdx),
        or32_rr(X::R10, X::Rdx),
    ];
    check(
        &got,
        &want,
        &[
            0x45, 0x31, 0xD2, 0x31, 0xD2, 0x66, 0x44, 0x0F, 0x2E, 0x44, 0x24, 0x08, 0x41, 0x0F,
            0x95, 0xC2, 0x0F, 0x9A, 0xC2, 0x41, 0x09, 0xD2,
        ],
    );
}

#[test]
fn an_integer_select_tests_then_moves() {
    let kind = |a| InstKind::Select(I, v(0), a, v(2));
    let homes = [
        (0, g(Gpr::RDI)),
        (1, g(Gpr::RSI)),
        (2, g(Gpr::R8)),
        (3, g(Gpr::R10)),
    ];
    let got = one(&[B, I, I, I], kind(v(1)), &homes, &[]).expect("covered");
    let want = [
        test_rr(X::Rdi, X::Rdi),
        torajs_x86::mov_rr(X::R10, X::R8),
        cmovcc_rr(Cond::Ne, X::R10, X::Rsi),
    ];
    check(
        &got,
        &want,
        &[0x48, 0x85, 0xFF, 0x4D, 0x89, 0xC2, 0x4C, 0x0F, 0x45, 0xD6],
    );
    let got = one(&[B, I, I, I], kind(Operand::ConstI64(0)), &homes, &[]).expect("covered");
    let want = [
        xor32_rr(X::Rax, X::Rax),
        test_rr(X::Rdi, X::Rdi),
        torajs_x86::mov_rr(X::R10, X::R8),
        cmovcc_rr(Cond::Ne, X::R10, X::Rax),
    ];
    check(
        &got,
        &want,
        &[
            0x31, 0xC0, 0x48, 0x85, 0xFF, 0x4D, 0x89, 0xC2, 0x4C, 0x0F, 0x45, 0xD0,
        ],
    );
}

#[test]
fn an_f64_select_branches_around_one_move() {
    let kind = InstKind::Select(F, v(0), v(1), v(2));
    let homes = [
        (0, g(Gpr::RDI)),
        (1, f(Fpr::XMM1)),
        (2, f(Fpr::XMM2)),
        (3, f(Fpr::XMM8)),
    ];
    let got = one(&[B, F, F, F], kind.clone(), &homes, &[]).expect("covered");
    let want = [
        movapd_xx(Xmm::Xmm8, Xmm::Xmm2),
        test_rr(X::Rdi, X::Rdi),
        jcc_rel8(Cond::E, 5),
        movapd_xx(Xmm::Xmm8, Xmm::Xmm1),
    ];
    check(
        &got,
        &want,
        &[
            0x66, 0x44, 0x0F, 0x28, 0xC2, 0x48, 0x85, 0xFF, 0x74, 0x05, 0x66, 0x44, 0x0F, 0x28,
            0xC1,
        ],
    );
    let homes = [
        (0, g(Gpr::RDI)),
        (1, f(Fpr::XMM1)),
        (2, f(Fpr::XMM2)),
        (3, f(Fpr::XMM1)),
    ];
    let got = one(&[B, F, F, F], kind, &homes, &[]).expect("covered");
    let want = [
        test_rr(X::Rdi, X::Rdi),
        jcc_rel8(Cond::Ne, 4),
        movapd_xx(Xmm::Xmm1, Xmm::Xmm2),
    ];
    check(
        &got,
        &want,
        &[0x48, 0x85, 0xFF, 0x75, 0x04, 0x66, 0x0F, 0x28, 0xCA],
    );
}
