//! Integer arithmetic, checked against the encoder and against GNU as
//! (`as --64`, Intel syntax) bytes written out literally.

use torajs_core::ssa::{BinOp, InstKind, Operand, Type};
use torajs_x86::{
    Cond, Gpr as X, Index, Mem, Scale, add_ri, add_rr, and_ri, bsf_rr, cmovcc_rr, imul_rr,
    imul_rri, lea_rm, mov_mr, mov_rm, mov_rr, mov32_ri, movabs, neg_r, popcnt_rr, sar_ri, shl_rcl,
    shl_ri, sub_rm,
};

use super::tests::{check, one};
use crate::reg::{Gpr, Reg};

const I: Type = Type::I64;

fn g(r: Gpr) -> Reg {
    Reg::Gpr(r)
}

fn v(i: u32) -> Operand {
    Operand::Value(torajs_core::ssa::ValueId(i))
}

fn sp(d: i32) -> Mem {
    Mem::base_disp(X::Rsp, d)
}

/// `v2 = v0 op v1` under `homes`.
fn bin(op: BinOp, a: Operand, b: Operand, homes: &[(u32, Reg)]) -> Vec<u8> {
    one(&[I, I, I], InstKind::BinOp(op, a, b), homes, &[]).expect("covered")
}

#[test]
fn add_moves_the_left_operand_into_the_result_first() {
    let homes = [(0, g(Gpr::R8)), (1, g(Gpr::R9)), (2, g(Gpr::R10))];
    let got = bin(BinOp::Add, v(0), v(1), &homes);
    check(
        &got,
        &[mov_rr(X::R10, X::R8), add_rr(X::R10, X::R9)],
        &[0x4D, 0x89, 0xC2, 0x4D, 0x01, 0xCA],
    );
}

#[test]
fn a_small_constant_subtracts_through_lea() {
    let homes = [(0, g(Gpr::RBX)), (2, g(Gpr::R13))];
    let got = bin(BinOp::Sub, v(0), Operand::ConstI64(5), &homes);
    check(
        &got,
        &[lea_rm(X::R13, Mem::base_disp(X::Rbx, -5))],
        &[0x4C, 0x8D, 0x6B, 0xFB],
    );
}

#[test]
fn a_constant_past_32_bits_is_materialized() {
    let homes = [(0, g(Gpr::RDI)), (2, g(Gpr::R10))];
    let got = bin(BinOp::Add, v(0), Operand::ConstI64(1 << 32), &homes);
    let want = [
        movabs(X::Rcx, 1 << 32),
        mov_rr(X::R10, X::Rdi),
        add_rr(X::R10, X::Rcx),
    ];
    check(
        &got,
        &want,
        &[
            0x48, 0xB9, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x49, 0x89, 0xFA, 0x49,
            0x01, 0xCA,
        ],
    );
}

#[test]
fn and_takes_a_32_bit_immediate() {
    let homes = [(0, g(Gpr::RSI)), (2, g(Gpr::R15))];
    let got = bin(BinOp::And, v(0), Operand::ConstI64(0xFF), &homes);
    check(
        &got,
        &[mov_rr(X::R15, X::Rsi), and_ri(X::R15, 0xFF)],
        &[0x49, 0x89, 0xF7, 0x49, 0x81, 0xE7, 0xFF, 0x00, 0x00, 0x00],
    );
}

#[test]
fn multiplies_take_imul_a_shift_or_lea() {
    let homes = [(0, g(Gpr::R12)), (1, g(Gpr::RSI)), (2, g(Gpr::R14))];
    let got = bin(BinOp::Mul, v(0), Operand::ConstI64(7), &homes);
    check(
        &got,
        &[imul_rri(X::R14, X::R12, 7)],
        &[0x4D, 0x6B, 0xF4, 0x07],
    );
    let got = bin(BinOp::Mul, Operand::ConstI64(8), v(0), &homes);
    check(
        &got,
        &[mov_rr(X::R14, X::R12), shl_ri(X::R14, 3)],
        &[0x4D, 0x89, 0xE6, 0x49, 0xC1, 0xE6, 0x03],
    );
    let homes = [(0, g(Gpr::R13)), (2, g(Gpr::R10))];
    let got = bin(BinOp::Mul, v(0), Operand::ConstI64(9), &homes);
    let r13_9 = Mem::base_index(X::R13, Index::new(X::R13).unwrap(), Scale::X8, 0);
    check(
        &got,
        &[lea_rm(X::R10, r13_9)],
        &[0x4F, 0x8D, 0x54, 0xED, 0x00],
    );
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::RSI)), (2, g(Gpr::R8))];
    let got = bin(BinOp::Mul, v(0), v(1), &homes);
    check(
        &got,
        &[mov_rr(X::R8, X::Rdi), imul_rr(X::R8, X::Rsi)],
        &[0x49, 0x89, 0xF8, 0x4C, 0x0F, 0xAF, 0xC6],
    );
}

#[test]
fn a_constant_factor_on_the_left_is_the_immediate() {
    let homes = [(1, g(Gpr::RSI)), (2, g(Gpr::R14))];
    let got = bin(BinOp::Mul, Operand::ConstI64(1000), v(1), &homes);
    check(
        &got,
        &[imul_rri(X::R14, X::Rsi, 1000)],
        &[0x4C, 0x69, 0xF6, 0xE8, 0x03, 0x00, 0x00],
    );
    let homes = [(1, g(Gpr::R12)), (2, g(Gpr::RDI))];
    let got = bin(BinOp::Mul, Operand::ConstI64(-3), v(1), &homes);
    check(
        &got,
        &[imul_rri(X::Rdi, X::R12, -3)],
        &[0x49, 0x6B, 0xFC, 0xFD],
    );
    let homes = [(1, Reg::SpillGpr(16)), (2, g(Gpr::R9))];
    let got = bin(BinOp::Mul, Operand::ConstI64(-70000), v(1), &homes);
    check(
        &got,
        &[mov_rm(X::Rcx, sp(16)), imul_rri(X::R9, X::Rcx, -70000)],
        &[
            0x48, 0x8B, 0x4C, 0x24, 0x10, 0x4C, 0x69, 0xC9, 0x90, 0xEE, 0xFE, 0xFF,
        ],
    );
}

#[test]
fn spilled_operands_reload_and_a_spilled_result_is_stored() {
    let homes = [
        (0, Reg::SpillGpr(8)),
        (1, Reg::SpillGpr(16)),
        (2, Reg::SpillGpr(24)),
    ];
    let got = bin(BinOp::Sub, v(0), v(1), &homes);
    let want = [
        mov_rm(X::Rax, sp(8)),
        mov_rr(X::R11, X::Rax),
        sub_rm(X::R11, sp(16)),
        mov_mr(sp(24), X::R11),
    ];
    check(
        &got,
        &want,
        &[
            0x48, 0x8B, 0x44, 0x24, 0x08, 0x49, 0x89, 0xC3, 0x4C, 0x2B, 0x5C, 0x24, 0x10, 0x4C,
            0x89, 0x5C, 0x24, 0x18,
        ],
    );
}

#[test]
fn a_variable_shift_counts_in_cl_and_a_constant_one_modulo_64() {
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::RSI)), (2, g(Gpr::R10))];
    let got = bin(BinOp::Shl, v(0), v(1), &homes);
    let want = [
        mov_rr(X::Rcx, X::Rsi),
        mov_rr(X::R10, X::Rdi),
        shl_rcl(X::R10),
    ];
    check(
        &got,
        &want,
        &[0x48, 0x89, 0xF1, 0x49, 0x89, 0xFA, 0x49, 0xD3, 0xE2],
    );
    let homes = [(0, g(Gpr::R9)), (2, g(Gpr::R10))];
    let got = bin(BinOp::AShr, v(0), Operand::ConstI64(65), &homes);
    check(
        &got,
        &[mov_rr(X::R10, X::R9), sar_ri(X::R10, 1)],
        &[0x4D, 0x89, 0xCA, 0x49, 0xD1, 0xFA],
    );
}

#[test]
fn unary_operations() {
    let un = |kind, homes: &[(u32, Reg)]| one(&[I, I], kind, homes, &[]).expect("covered");
    let homes = [(0, g(Gpr::RBX)), (1, g(Gpr::R10))];
    let got = un(InstKind::Neg(v(0)), &homes);
    check(
        &got,
        &[mov_rr(X::R10, X::Rbx), neg_r(X::R10)],
        &[0x49, 0x89, 0xDA, 0x49, 0xF7, 0xDA],
    );
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::R10))];
    let got = un(InstKind::Ctpop(v(0)), &homes);
    check(
        &got,
        &[popcnt_rr(X::R10, X::Rdi)],
        &[0xF3, 0x4C, 0x0F, 0xB8, 0xD7],
    );
    let homes = [(0, g(Gpr::R8)), (1, g(Gpr::RSI))];
    let got = un(InstKind::Cttz(v(0)), &homes);
    let want = [
        mov32_ri(X::Rcx, 64),
        bsf_rr(X::Rsi, X::R8),
        cmovcc_rr(Cond::E, X::Rsi, X::Rcx),
    ];
    check(
        &got,
        &want,
        &[
            0xB9, 0x40, 0x00, 0x00, 0x00, 0x49, 0x0F, 0xBC, 0xF0, 0x48, 0x0F, 0x44, 0xF1,
        ],
    );
}

#[test]
fn an_add_of_a_constant_into_its_own_register_keeps_add() {
    // the result shares its operand's home only in a hand-built
    // assignment; the two-address form still holds
    let homes = [(0, g(Gpr::R10)), (2, g(Gpr::R10))];
    let got = bin(BinOp::Add, v(0), Operand::ConstI64(1), &homes);
    check(&got, &[add_ri(X::R10, 1)], &[0x49, 0x83, 0xC2, 0x01]);
}

#[test]
fn a_float_remainder_is_not_covered() {
    let kind = InstKind::BinOp(BinOp::FRem, v(0), v(1));
    let f = Type::F64;
    let homes = [
        (0, Reg::Fpr(crate::reg::Fpr::XMM0)),
        (1, Reg::Fpr(crate::reg::Fpr::XMM1)),
    ];
    assert_eq!(one(&[f, f, f], kind, &homes, &[]), None);
}
