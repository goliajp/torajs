//! A result homed in the register of an operand the instruction reads
//! for the last time, which the allocator allows: the emitters must not
//! write that register before they have read the operand. Checked
//! against the encoder and against the bytes LLVM MC (`llvm-mc
//! -triple=x86_64`, Intel syntax) assembles the same text into,
//! written out literally.

use torajs_core::ssa::{IPred, InstKind, Operand, Type};
use torajs_x86::{Cond, Gpr as X, cmp_rr, movzx8_rr, setcc8_r, test_rr};

use super::tests::{check, one, v};
use crate::reg::{Gpr, Reg};

const I: Type = Type::I64;
const B: Type = Type::Bool;

fn g(r: Gpr) -> Reg {
    Reg::Gpr(r)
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
