//! Indirect calls, the `fmod` call of a float remainder and a spilled
//! result, checked against the encoder and against GNU as (`as --64`,
//! Intel syntax) bytes written out literally.

use torajs_core::ssa::{BinOp, FuncId, InstKind, SigId, Type};
use torajs_x86::{Gpr as X, Mem, Xmm, call_r, call_rel32, mov_mr, mov_rm, mov_rr, movapd_xx};

use super::call_tests::{F, I, call_site, g, len, same, site, v, x};
use super::tests::check;
use crate::reg::{Fpr, Gpr, Reg};
use crate::reloc::CallTarget;

#[test]
fn an_indirect_target_in_an_argument_register_moves_to_r11_first() {
    // v2 = (*v0)(v1), v0 in rdi, v1 in rsi
    let homes = [(0, g(Gpr::RDI)), (1, g(Gpr::RSI)), (2, g(Gpr::R10))];
    let kind = InstKind::CallIndirect(
        torajs_core::ssa::IndirectTag::post_settle(),
        SigId(0),
        v(0),
        vec![v(1)],
    );
    let (got, relocs) = site(&[Type::Ptr, I, I], (kind, true), &homes, &[], &[]);
    let want = [
        mov_rr(X::R11, X::Rdi),
        mov_rr(X::Rdi, X::Rsi),
        call_r(X::R11),
        mov_rr(X::R10, X::Rax),
    ];
    check(
        &got,
        &want,
        &[
            0x49, 0x89, 0xFB, 0x48, 0x89, 0xF7, 0x41, 0xFF, 0xD3, 0x49, 0x89, 0xC2,
        ],
    );
    assert!(relocs.is_empty());
}

#[test]
fn an_indirect_target_elsewhere_is_called_where_it_is() {
    let kind = || {
        InstKind::CallIndirect(
            torajs_core::ssa::IndirectTag::post_settle(),
            SigId(0),
            v(0),
            vec![v(1)],
        )
    };
    let homes = [(0, g(Gpr::R10)), (1, g(Gpr::RSI))];
    let (got, _) = site(&[Type::Ptr, I], (kind(), false), &homes, &[], &[]);
    check(
        &got,
        &[mov_rr(X::Rdi, X::Rsi), call_r(X::R10)],
        &[0x48, 0x89, 0xF7, 0x41, 0xFF, 0xD2],
    );
    let homes = [(0, Reg::SpillGpr(24)), (1, g(Gpr::RSI))];
    let (got, _) = site(&[Type::Ptr, I], (kind(), false), &homes, &[], &[]);
    let want = [
        mov_rr(X::Rdi, X::Rsi),
        mov_rm(X::R11, Mem::base_disp(X::Rsp, 24)),
        call_r(X::R11),
    ];
    check(
        &got,
        &want,
        &[
            0x48, 0x89, 0xF7, 0x4C, 0x8B, 0x5C, 0x24, 0x18, 0x41, 0xFF, 0xD3,
        ],
    );
}

#[test]
fn a_float_remainder_calls_fmod() {
    let homes = [(0, x(Fpr::XMM1)), (1, x(Fpr::XMM2)), (2, x(Fpr::XMM3))];
    let kind = InstKind::BinOp(BinOp::FRem, v(0), v(1));
    let (got, relocs) = site(&[F, F, F], (kind, true), &homes, &[], &[]);
    let head = [
        movapd_xx(Xmm::Xmm0, Xmm::Xmm1),
        movapd_xx(Xmm::Xmm1, Xmm::Xmm2),
    ];
    let mut want = head.to_vec();
    want.extend([call_rel32(), movapd_xx(Xmm::Xmm3, Xmm::Xmm0)]);
    check(
        &got,
        &want,
        &[
            0x66, 0x0F, 0x28, 0xC1, 0x66, 0x0F, 0x28, 0xCA, 0xE8, 0xFC, 0xFF, 0xFF, 0xFF, 0x66,
            0x0F, 0x28, 0xD8,
        ],
    );
    let fmod = CallTarget::Extern(super::call::FMOD_SYM.into());
    same(&relocs, call_site(len(&head) + 1, fmod));
}

#[test]
fn a_spilled_result_is_stored_from_rax() {
    let homes = [(0, Reg::SpillGpr(16))];
    let kind = InstKind::Call(
        torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
        Vec::new(),
    );
    let (got, _) = site(&[I], (kind, true), &homes, &[], &[]);
    let want = [call_rel32(), mov_mr(Mem::base_disp(X::Rsp, 16), X::Rax)];
    check(
        &got,
        &want,
        &[0xE8, 0xFC, 0xFF, 0xFF, 0xFF, 0x48, 0x89, 0x44, 0x24, 0x10],
    );
}
