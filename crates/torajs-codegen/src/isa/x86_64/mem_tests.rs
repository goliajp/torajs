//! Loads, stores and copies, checked against the encoder and
//! against GNU as (`as --64`, Intel syntax) bytes written out literally.

use torajs_core::ssa::{InstKind, Operand, Type};
use torajs_x86::{
    Gpr as X, Index, Mem, Scale, Xmm, lea_rm, mov_mi32, mov_mr, mov_rm, mov32_mi, mov32_mr,
    mov32_rm, movabs, movsd_mx, movsd_xm, movzx8_rm, movzx16_rm,
};

use super::tests::{check, one};
use crate::reg::{Fpr, Gpr, Reg};

const I: Type = Type::I64;
const F: Type = Type::F64;
const P: Type = Type::Ptr;
const V: Type = Type::Void;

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

fn ix(base: X, i: X, s: Scale) -> Mem {
    Mem::base_index(base, Index::new(i).unwrap(), s, 0)
}

fn emit(types: &[Type], kind: InstKind, homes: &[(u32, Reg)]) -> Vec<u8> {
    one(types, kind, homes, &[]).expect("covered")
}

#[test]
fn loads_by_width() {
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::R10))];
    let got = emit(&[P, I], InstKind::Load(I, v(0), 16), &homes);
    check(
        &got,
        &[mov_rm(X::R10, at(X::Rdi, 16))],
        &[0x4C, 0x8B, 0x57, 0x10],
    );
    let homes = [(0, g(Gpr::R13)), (1, g(Gpr::R8))];
    let got = emit(&[P, Type::I32], InstKind::Load(Type::I32, v(0), 4), &homes);
    check(
        &got,
        &[mov32_rm(X::R8, at(X::R13, 4))],
        &[0x45, 0x8B, 0x45, 0x04],
    );
    let homes = [(0, g(Gpr::R12)), (1, f(Fpr::XMM2))];
    let got = emit(&[P, F], InstKind::Load(F, v(0), 1 << 32), &homes);
    let want = [
        movabs(X::Rdx, 1 << 32),
        movsd_xm(Xmm::Xmm2, ix(X::R12, X::Rdx, Scale::X1)),
    ];
    check(
        &got,
        &want,
        &[
            0x48, 0xBA, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0xF2, 0x41, 0x0F, 0x10,
            0x14, 0x14,
        ],
    );
}

#[test]
fn a_spilled_alloca_folds_into_an_rsp_address() {
    let homes = [(0, Reg::SpillGpr(32)), (1, g(Gpr::R10))];
    let got = one(&[P, I], InstKind::Load(I, v(0), 8), &homes, &[(0, 32)]).expect("covered");
    check(
        &got,
        &[mov_rm(X::R10, at(X::Rsp, 40))],
        &[0x4C, 0x8B, 0x54, 0x24, 0x28],
    );
    let homes = [(0, g(Gpr::R10))];
    let got = one(&[P], InstKind::Alloca(I), &homes, &[(0, 16)]).expect("covered");
    check(
        &got,
        &[lea_rm(X::R10, at(X::Rsp, 16))],
        &[0x4C, 0x8D, 0x54, 0x24, 0x10],
    );
    let got = one(
        &[P],
        InstKind::Alloca(I),
        &[(0, Reg::SpillGpr(16))],
        &[(0, 16)],
    );
    assert_eq!(got, Some(Vec::new()));
}

#[test]
fn stores_by_width_and_constant() {
    let store = |val, off, homes: &[(u32, Reg)], types: &[Type]| {
        emit(types, InstKind::Store(val, v(0), off), homes)
    };
    let rdi = [(0, g(Gpr::RDI))];
    let got = store(Operand::ConstI32(7), 8, &rdi, &[P, V]);
    check(
        &got,
        &[mov32_mi(at(X::Rdi, 8), 7)],
        &[0xC7, 0x47, 0x08, 0x07, 0x00, 0x00, 0x00],
    );
    let got = store(Operand::ConstF64(0.0), 0, &rdi, &[P, V]);
    check(
        &got,
        &[mov_mi32(at(X::Rdi, 0), 0)],
        &[0x48, 0xC7, 0x07, 0x00, 0x00, 0x00, 0x00],
    );
    let got = store(Operand::ConstF64(1.5), 0, &rdi, &[P, V]);
    let want = [
        movabs(X::Rax, 1.5f64.to_bits()),
        mov_mr(at(X::Rdi, 0), X::Rax),
    ];
    check(
        &got,
        &want,
        &[
            0x48, 0xB8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xF8, 0x3F, 0x48, 0x89, 0x07,
        ],
    );
    let homes = [(0, g(Gpr::R8)), (1, g(Gpr::R9))];
    let got = store(v(1), 0, &homes, &[P, I, V]);
    check(&got, &[mov_mr(at(X::R8, 0), X::R9)], &[0x4D, 0x89, 0x08]);
    let homes = [(0, g(Gpr::RDI)), (1, f(Fpr::XMM4))];
    let got = store(v(1), 8, &homes, &[P, F, V]);
    check(
        &got,
        &[movsd_mx(at(X::Rdi, 8), Xmm::Xmm4)],
        &[0xF2, 0x0F, 0x11, 0x67, 0x08],
    );
    let homes = [(0, g(Gpr::RSI)), (1, Reg::SpillGpr(8))];
    let got = store(v(1), 12, &homes, &[P, Type::I32, V]);
    let want = [
        mov_rm(X::Rax, at(X::Rsp, 8)),
        mov32_mr(at(X::Rsi, 12), X::Rax),
    ];
    check(
        &got,
        &want,
        &[0x48, 0x8B, 0x44, 0x24, 0x08, 0x89, 0x46, 0x0C],
    );
}

#[test]
fn indexed_accesses() {
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::RSI)), (2, g(Gpr::R10))];
    let got = emit(&[P, I, I], InstKind::LoadDynScaled8(I, v(0), v(1)), &homes);
    check(
        &got,
        &[mov_rm(X::R10, ix(X::Rdi, X::Rsi, Scale::X8))],
        &[0x4C, 0x8B, 0x14, 0xF7],
    );
    let got = emit(
        &[P, I, I],
        InstKind::LoadDynScaled8(I, v(0), Operand::ConstI64(2)),
        &homes,
    );
    check(
        &got,
        &[mov_rm(X::R10, at(X::Rdi, 16))],
        &[0x4C, 0x8B, 0x57, 0x10],
    );
    let homes = [(0, g(Gpr::R8)), (1, g(Gpr::R9)), (2, f(Fpr::XMM8))];
    let got = emit(&[P, I, F], InstKind::LoadDyn(F, v(0), v(1)), &homes);
    check(
        &got,
        &[movsd_xm(Xmm::Xmm8, ix(X::R8, X::R9, Scale::X1))],
        &[0xF2, 0x47, 0x0F, 0x10, 0x04, 0x08],
    );
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::RSI)), (2, g(Gpr::R10))];
    let got = emit(&[P, I, I, V], InstKind::StoreDyn(v(2), v(0), v(1)), &homes);
    check(
        &got,
        &[mov_mr(ix(X::Rdi, X::Rsi, Scale::X1), X::R10)],
        &[0x4C, 0x89, 0x14, 0x37],
    );
    let homes = [(0, Reg::SpillGpr(8)), (1, g(Gpr::R8)), (2, f(Fpr::XMM3))];
    let got = emit(
        &[P, I, F, V],
        InstKind::StoreDynScaled8(v(2), v(0), v(1)),
        &homes,
    );
    let want = [
        mov_rm(X::Rcx, at(X::Rsp, 8)),
        movsd_mx(ix(X::Rcx, X::R8, Scale::X8), Xmm::Xmm3),
    ];
    check(
        &got,
        &want,
        &[
            0x48, 0x8B, 0x4C, 0x24, 0x08, 0xF2, 0x42, 0x0F, 0x11, 0x1C, 0xC1,
        ],
    );
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::RSI)), (2, g(Gpr::R10))];
    let got = emit(
        &[P, I, I],
        InstKind::LoadU8Dyn(v(0), Operand::ConstI64(3)),
        &homes,
    );
    check(
        &got,
        &[movzx8_rm(X::R10, at(X::Rdi, 3))],
        &[0x44, 0x0F, 0xB6, 0x57, 0x03],
    );
    let got = emit(&[P, I, I], InstKind::LoadU16Dyn(v(0), v(1)), &homes);
    check(
        &got,
        &[movzx16_rm(X::R10, ix(X::Rdi, X::Rsi, Scale::X2))],
        &[0x44, 0x0F, 0xB7, 0x14, 0x77],
    );
}

#[test]
fn copies() {
    let got = emit(
        &[I],
        InstKind::Copy(I, Operand::ConstI64(-1)),
        &[(0, Reg::SpillGpr(8))],
    );
    check(
        &got,
        &[mov_mi32(at(X::Rsp, 8), -1)],
        &[0x48, 0xC7, 0x44, 0x24, 0x08, 0xFF, 0xFF, 0xFF, 0xFF],
    );
    let got = emit(
        &[I],
        InstKind::Copy(I, Operand::ConstI64(0x1_2345_6789)),
        &[(0, g(Gpr::R10))],
    );
    check(
        &got,
        &[movabs(X::R10, 0x1_2345_6789)],
        &[0x49, 0xBA, 0x89, 0x67, 0x45, 0x23, 0x01, 0x00, 0x00, 0x00],
    );
    let homes = [(0, Reg::SpillFpr(8)), (1, f(Fpr::XMM3))];
    let got = emit(&[F, F], InstKind::Copy(F, v(0)), &homes);
    check(
        &got,
        &[movsd_xm(Xmm::Xmm3, at(X::Rsp, 8))],
        &[0xF2, 0x0F, 0x10, 0x5C, 0x24, 0x08],
    );
    let homes = [(0, g(Gpr::R9)), (1, g(Gpr::R9))];
    assert_eq!(
        emit(&[P, I], InstKind::PtrToInt(v(0)), &homes),
        Vec::<u8>::new()
    );
}
