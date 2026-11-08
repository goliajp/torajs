//! A result homed in the register of an operand the instruction reads
//! for the last time, which the allocator allows: the emitters must not
//! write that register before they have read the operand. Checked
//! against the encoder and against the bytes LLVM MC (`llvm-mc
//! -triple=x86_64`, Intel syntax) assembles the same text into,
//! written out literally.

use torajs_core::ssa::{BinOp, IPred, InstKind, Operand, Type};
use torajs_x86::{
    Cond, Gpr as X, Xmm, add_rr, addsd_xx, cmp_rr, imul_rr, mov_rr, movapd_xx, movzx8_rr, setcc8_r,
    sub_rr, subsd_xx, test_rr,
};

use super::tests::{check, one, v};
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

/// `v2 = v0 op v1`, each of type `ty`, under `homes`.
fn bin(ty: Type, op: BinOp, homes: &[(u32, Reg)]) -> Vec<u8> {
    let kind = InstKind::BinOp(op, v(0), v(1));
    one(&[ty, ty, ty], kind, homes, &[]).expect("covered")
}

fn icmp(p: IPred, a: Operand, b: Operand, homes: &[(u32, Reg)]) -> Vec<u8> {
    one(&[I, I, B], InstKind::ICmp(p, a, b), homes, &[]).expect("covered")
}

#[test]
fn a_compare_into_its_left_operand_widens_after_setcc() {
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::R8)), (2, g(Gpr::RDI))];
    let got = icmp(IPred::Slt, v(0), v(1), &homes);
    let want = [
        cmp_rr(X::Rdi, X::R8),
        setcc8_r(Cond::L, X::Rdi),
        movzx8_rr(X::Rdi, X::Rdi),
    ];
    check(
        &got,
        &want,
        &[
            0x4C, 0x39, 0xC7, 0x40, 0x0F, 0x9C, 0xC7, 0x40, 0x0F, 0xB6, 0xFF,
        ],
    );
    let homes = [(0, g(Gpr::R9)), (2, g(Gpr::R9))];
    let got = icmp(IPred::Eq, v(0), Operand::ConstPtrNull, &homes);
    let want = [
        test_rr(X::R9, X::R9),
        setcc8_r(Cond::E, X::R9),
        movzx8_rr(X::R9, X::R9),
    ];
    check(
        &got,
        &want,
        &[
            0x4D, 0x85, 0xC9, 0x41, 0x0F, 0x94, 0xC1, 0x45, 0x0F, 0xB6, 0xC9,
        ],
    );
}

#[test]
fn a_compare_into_its_right_operand_widens_after_setcc() {
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::R8)), (2, g(Gpr::R8))];
    let got = icmp(IPred::Eq, v(0), v(1), &homes);
    let want = [
        cmp_rr(X::Rdi, X::R8),
        setcc8_r(Cond::E, X::R8),
        movzx8_rr(X::R8, X::R8),
    ];
    check(
        &got,
        &want,
        &[
            0x4C, 0x39, 0xC7, 0x41, 0x0F, 0x94, 0xC0, 0x45, 0x0F, 0xB6, 0xC0,
        ],
    );
}

#[test]
fn a_commuting_operation_into_its_right_operand_swaps_the_operands() {
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::R8)), (2, g(Gpr::R8))];
    let got = bin(I, BinOp::Add, &homes);
    check(&got, &[add_rr(X::R8, X::Rdi)], &[0x49, 0x01, 0xF8]);
    let got = bin(I, BinOp::Mul, &homes);
    check(&got, &[imul_rr(X::R8, X::Rdi)], &[0x4C, 0x0F, 0xAF, 0xC7]);
    let homes = [(0, f(Fpr::XMM1)), (1, f(Fpr::XMM2)), (2, f(Fpr::XMM2))];
    let got = bin(F, BinOp::FAdd, &homes);
    check(
        &got,
        &[addsd_xx(Xmm::Xmm2, Xmm::Xmm1)],
        &[0xF2, 0x0F, 0x58, 0xD1],
    );
}

#[test]
fn a_subtraction_into_its_right_operand_reads_it_from_scratch() {
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::R8)), (2, g(Gpr::R8))];
    let got = bin(I, BinOp::Sub, &homes);
    let want = [
        mov_rr(X::Rcx, X::R8),
        mov_rr(X::R8, X::Rdi),
        sub_rr(X::R8, X::Rcx),
    ];
    check(
        &got,
        &want,
        &[0x4C, 0x89, 0xC1, 0x49, 0x89, 0xF8, 0x49, 0x29, 0xC8],
    );
    let homes = [(0, f(Fpr::XMM1)), (1, f(Fpr::XMM2)), (2, f(Fpr::XMM2))];
    let got = bin(F, BinOp::FSub, &homes);
    let want = [
        movapd_xx(Xmm::Xmm14, Xmm::Xmm2),
        movapd_xx(Xmm::Xmm2, Xmm::Xmm1),
        subsd_xx(Xmm::Xmm2, Xmm::Xmm14),
    ];
    check(
        &got,
        &want,
        &[
            0x66, 0x44, 0x0F, 0x28, 0xF2, 0x66, 0x0F, 0x28, 0xD1, 0xF2, 0x41, 0x0F, 0x5C, 0xD6,
        ],
    );
}
