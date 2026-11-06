//! NaN-box encoding, checked against the encoder and against LLVM MC
//! (`clang -target x86_64-unknown-linux-gnu`, Intel syntax) bytes
//! written out literally.

use torajs_abi::nanbox::{DOUBLE_ENCODE_OFFSET, TAG_TYPE_NUMBER};
use torajs_core::ssa::{InstKind, Operand, Type};
use torajs_x86::{
    Cond, Gpr as X, Mem, Xmm, add_rr, cmovcc_rr, cmp_rr, cmp32_ri, cvtsi2sd_xr, jcc_rel8, jmp_rel8,
    lea_rm, mov_mr, mov_rr, mov32_ri, mov32_rr, movabs, movq_rx, movsxd_rr, or_rr, setcc8_r,
    shr_ri, test_rr, xor32_rr,
};

use super::call_tests::{g, v};
use super::tests::{check, one};
use crate::reg::{Gpr, Reg};

const ANY: Type = Type::Any;

fn boxed(arg: Type, kind: InstKind, homes: &[(u32, Reg)]) -> Vec<u8> {
    one(&[arg, ANY], kind, homes, &[]).expect("covered")
}

#[test]
fn an_int32_takes_the_number_tag_and_a_wider_int_becomes_a_double() {
    let homes = [(0, g(Gpr::RSI)), (1, g(Gpr::R10))];
    let got = boxed(Type::I64, InstKind::BoxAny(2, v(0)), &homes);
    let want = [
        movsxd_rr(X::Rcx, X::Rsi),
        cmp_rr(X::Rcx, X::Rsi),
        jcc_rel8(Cond::Ne, 0x12),
        mov32_rr(X::R10, X::Rsi),
        movabs(X::Rcx, TAG_TYPE_NUMBER),
        or_rr(X::R10, X::Rcx),
        jmp_rel8(0x17),
        cvtsi2sd_xr(Xmm::Xmm13, X::Rsi),
        movq_rx(X::R10, Xmm::Xmm13),
        movabs(X::Rcx, DOUBLE_ENCODE_OFFSET),
        add_rr(X::R10, X::Rcx),
    ];
    let gas = [
        0x48, 0x63, 0xCE, 0x48, 0x39, 0xF1, 0x75, 0x12, 0x41, 0x89, 0xF2, 0x48, 0xB9, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0xFE, 0xFF, 0x49, 0x09, 0xCA, 0xEB, 0x17, 0xF2, 0x4C, 0x0F, 0x2A,
        0xEE, 0x66, 0x4D, 0x0F, 0x7E, 0xEA, 0x48, 0xB9, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x07,
        0x00, 0x49, 0x01, 0xCA,
    ];
    check(&got, &want, &gas);
    // an i32 always fits
    let got = boxed(Type::I32, InstKind::BoxAny(2, v(0)), &homes);
    let want = [
        mov32_rr(X::R10, X::Rsi),
        movabs(X::Rcx, TAG_TYPE_NUMBER),
        or_rr(X::R10, X::Rcx),
    ];
    let gas = [
        0x41, 0x89, 0xF2, 0x48, 0xB9, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFE, 0xFF, 0x49, 0x09,
        0xCA,
    ];
    check(&got, &want, &gas);
}

#[test]
fn a_double_is_offset_and_a_colliding_nan_made_canonical() {
    let homes = [(0, g(Gpr::R8)), (1, g(Gpr::R9))];
    let got = boxed(Type::I64, InstKind::BoxAny(3, v(0)), &homes);
    let want = [
        movabs(X::Rcx, DOUBLE_ENCODE_OFFSET),
        add_rr(X::Rcx, X::R8),
        mov_rr(X::Rdx, X::Rcx),
        shr_ri(X::Rdx, 48),
        cmp32_ri(X::Rdx, 1),
        jcc_rel8(Cond::Be, 0x0D),
        cmp32_ri(X::Rdx, 0xFFFE),
        jcc_rel8(Cond::E, 0x05),
        mov_rr(X::R9, X::Rcx),
        jmp_rel8(0x0A),
        movabs(X::R9, 0x7FFF << 48),
    ];
    let gas = [
        0x48, 0xB9, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x07, 0x00, 0x4C, 0x01, 0xC1, 0x48, 0x89,
        0xCA, 0x48, 0xC1, 0xEA, 0x30, 0x83, 0xFA, 0x01, 0x76, 0x0D, 0x81, 0xFA, 0xFE, 0xFF, 0x00,
        0x00, 0x74, 0x05, 0x49, 0x89, 0xC9, 0xEB, 0x0A, 0x49, 0xB9, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0xFF, 0x7F,
    ];
    check(&got, &want, &gas);
}

#[test]
fn a_heap_pointer_is_itself_unless_null_and_a_bool_offsets_false() {
    // the result bound for a slot is staged in r11
    let homes = [(0, g(Gpr::RDI)), (1, Reg::SpillGpr(16))];
    let got = boxed(Type::Ptr, InstKind::BoxAny(4, v(0)), &homes);
    let want = [
        mov_rr(X::R11, X::Rdi),
        test_rr(X::R11, X::R11),
        mov32_ri(X::Rcx, 2),
        cmovcc_rr(Cond::E, X::R11, X::Rcx),
        mov_mr(Mem::base_disp(X::Rsp, 16), X::R11),
    ];
    let gas = [
        0x49, 0x89, 0xFB, 0x4D, 0x85, 0xDB, 0xB9, 0x02, 0x00, 0x00, 0x00, 0x4C, 0x0F, 0x44, 0xD9,
        0x4C, 0x89, 0x5C, 0x24, 0x10,
    ];
    check(&got, &want, &gas);
    let homes = [(0, g(Gpr::RSI)), (1, g(Gpr::R15))];
    let got = boxed(Type::I64, InstKind::BoxAny(1, v(0)), &homes);
    let want = [
        xor32_rr(X::Rcx, X::Rcx),
        test_rr(X::Rsi, X::Rsi),
        setcc8_r(Cond::Ne, X::Rcx),
        lea_rm(X::R15, Mem::base_disp(X::Rcx, 6)),
    ];
    let gas = [
        0x31, 0xC9, 0x48, 0x85, 0xF6, 0x0F, 0x95, 0xC1, 0x4C, 0x8D, 0x79, 0x06,
    ];
    check(&got, &want, &gas);
}

#[test]
fn a_constant_or_a_payload_free_tag_loads_its_encoding() {
    let homes = [(1, g(Gpr::R10))];
    let got = boxed(Type::I64, InstKind::BoxAny(2, Operand::ConstI64(7)), &homes);
    check(
        &got,
        &[movabs(X::R10, TAG_TYPE_NUMBER | 7)],
        &[0x49, 0xBA, 0x07, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFE, 0xFF],
    );
    // undefined reads no operand, even one in a slot
    let homes = [(0, Reg::SpillGpr(8)), (1, g(Gpr::R10))];
    let got = boxed(Type::I64, InstKind::BoxAny(5, v(0)), &homes);
    check(
        &got,
        &[mov32_ri(X::R10, 10)],
        &[0x41, 0xBA, 0x0A, 0x00, 0x00, 0x00],
    );
}
