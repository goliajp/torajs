//! Signed division and remainder, checked against the encoder and
//! against GNU as (`as --64`, Intel syntax) bytes written out literally.

use torajs_core::ssa::{BinOp, InstKind, Operand, Type};
use torajs_x86::{
    Cond, Gpr as X, cmp_ri, cqo, idiv_r, jcc_rel8, jmp_rel8, mov_rr, mov32_ri, neg_r, test_rr,
    xor32_rr,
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

/// `v2 = v0 op v1` under `homes`.
fn bin(op: BinOp, a: Operand, b: Operand, homes: &[(u32, Reg)]) -> Vec<u8> {
    one(&[I, I, I], InstKind::BinOp(op, a, b), homes, &[]).expect("covered")
}

/// `cqo; idiv rsi` behind the zero and -1 checks, with `zero` and
/// `neg1` the results there, read from `result`.
fn checked(zero: torajs_x86::Insn, neg1: torajs_x86::Insn, result: X) -> Vec<torajs_x86::Insn> {
    let (z, n) = (zero.len() as i8, neg1.len() as i8);
    vec![
        mov_rr(X::Rax, X::Rdi),
        test_rr(X::Rsi, X::Rsi),
        jcc_rel8(Cond::E, 4 + 2 + 2 + 3 + 2),
        cmp_ri(X::Rsi, -1),
        jcc_rel8(Cond::E, 2 + 3 + 2 + z + 2),
        cqo(),
        idiv_r(X::Rsi),
        jmp_rel8(z + 2 + n),
        zero,
        jmp_rel8(n),
        neg1,
        mov_rr(X::R10, result),
    ]
}

#[test]
fn a_variable_divisor_is_checked_for_zero_and_minus_one() {
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::RSI)), (2, g(Gpr::R10))];
    let got = bin(BinOp::SDiv, v(0), v(1), &homes);
    let want = checked(xor32_rr(X::Rax, X::Rax), neg_r(X::Rax), X::Rax);
    check(
        &got,
        &want,
        &[
            0x48, 0x89, 0xF8, 0x48, 0x85, 0xF6, 0x74, 0x0D, 0x48, 0x83, 0xFE, 0xFF, 0x74, 0x0B,
            0x48, 0x99, 0x48, 0xF7, 0xFE, 0xEB, 0x07, 0x31, 0xC0, 0xEB, 0x03, 0x48, 0xF7, 0xD8,
            0x49, 0x89, 0xC2,
        ],
    );
    let got = bin(BinOp::SRem, v(0), v(1), &homes);
    let want = checked(mov_rr(X::Rdx, X::Rax), xor32_rr(X::Rdx, X::Rdx), X::Rdx);
    check(
        &got,
        &want,
        &[
            0x48, 0x89, 0xF8, 0x48, 0x85, 0xF6, 0x74, 0x0D, 0x48, 0x83, 0xFE, 0xFF, 0x74, 0x0C,
            0x48, 0x99, 0x48, 0xF7, 0xFE, 0xEB, 0x07, 0x48, 0x89, 0xC2, 0xEB, 0x02, 0x31, 0xD2,
            0x49, 0x89, 0xD2,
        ],
    );
}

#[test]
fn a_constant_divisor_needs_no_check() {
    let homes = [(0, g(Gpr::R8)), (2, g(Gpr::R9))];
    let got = bin(BinOp::SRem, v(0), Operand::ConstI64(7), &homes);
    let want = [
        mov32_ri(X::Rcx, 7),
        mov_rr(X::Rax, X::R8),
        cqo(),
        idiv_r(X::Rcx),
        mov_rr(X::R9, X::Rdx),
    ];
    check(
        &got,
        &want,
        &[
            0xB9, 0x07, 0x00, 0x00, 0x00, 0x4C, 0x89, 0xC0, 0x48, 0x99, 0x48, 0xF7, 0xF9, 0x49,
            0x89, 0xD1,
        ],
    );
    let homes = [(0, g(Gpr::RDI)), (2, g(Gpr::R10))];
    let got = bin(BinOp::SDiv, v(0), Operand::ConstI64(-1), &homes);
    let want = [
        mov_rr(X::Rax, X::Rdi),
        neg_r(X::Rax),
        mov_rr(X::R10, X::Rax),
    ];
    check(
        &got,
        &want,
        &[0x48, 0x89, 0xF8, 0x48, 0xF7, 0xD8, 0x49, 0x89, 0xC2],
    );
    let got = bin(BinOp::SRem, v(0), Operand::ConstI64(0), &homes);
    let want = [
        mov_rr(X::Rax, X::Rdi),
        mov_rr(X::Rdx, X::Rax),
        mov_rr(X::R10, X::Rdx),
    ];
    check(
        &got,
        &want,
        &[0x48, 0x89, 0xF8, 0x48, 0x89, 0xC2, 0x49, 0x89, 0xD2],
    );
}
