//! A call's bool or I32 result, whose bits of rax above al / eax the
//! callee leaves unspecified, widened on the way to its home. Checked
//! against the encoder and against the bytes LLVM MC (`llvm-mc
//! -triple=x86_64`, Intel syntax) assembles the same text into,
//! written out literally.

use torajs_core::ssa::{FuncId, InstKind, Type};
use torajs_x86::{Gpr as X, Mem, call_rel32, mov_mr, mov32_rr, movzx8_rr};

use super::call_tests::{g, site};
use super::tests::check;
use crate::reg::{Gpr, Reg};

fn call_into(ty: Type, home: Reg) -> Vec<u8> {
    let kind = InstKind::Call(
        torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
        Vec::new(),
    );
    site(&[ty], (kind, true), &[(0, home)], &[], &[]).0
}

#[test]
fn a_bool_result_is_widened_from_al() {
    let got = call_into(Type::Bool, g(Gpr::R10));
    check(
        &got,
        &[call_rel32(), movzx8_rr(X::R10, X::Rax)],
        &[0xE8, 0xFC, 0xFF, 0xFF, 0xFF, 0x44, 0x0F, 0xB6, 0xD0],
    );
    let got = call_into(Type::Bool, Reg::SpillGpr(8));
    let want = [
        call_rel32(),
        movzx8_rr(X::Rax, X::Rax),
        mov_mr(Mem::base_disp(X::Rsp, 8), X::Rax),
    ];
    check(
        &got,
        &want,
        &[
            0xE8, 0xFC, 0xFF, 0xFF, 0xFF, 0x0F, 0xB6, 0xC0, 0x48, 0x89, 0x44, 0x24, 0x08,
        ],
    );
}

#[test]
fn an_i32_result_is_widened_from_eax() {
    let got = call_into(Type::I32, g(Gpr::RDI));
    check(
        &got,
        &[call_rel32(), mov32_rr(X::Rdi, X::Rax)],
        &[0xE8, 0xFC, 0xFF, 0xFF, 0xFF, 0x89, 0xC7],
    );
}
