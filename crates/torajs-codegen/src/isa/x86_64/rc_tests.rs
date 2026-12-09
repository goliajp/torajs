//! Refcount retain and release, checked against the encoder and
//! against LLVM MC (`clang -target x86_64-unknown-linux-gnu`, Intel
//! syntax) bytes written out literally; the release's `call` assembled
//! with its rel32 field holding -4.

use torajs_core::ssa::{InstKind, Operand, Type};
use torajs_x86::{
    Cond, Gpr as X, Insn, Mem, Xmm, add32_mi, bt_ri, call_rel32, cmp32_ri, jcc_rel8, jcc_rel32,
    jmp_rel8, mov_mr, mov_rm, mov_rr, movsd_mx, movsd_xm, movzx16_rm, shr_ri, sub32_mi, test_rr,
    test8_mi, test32_rr,
};

use super::call_tests::{call_site, g, len, same, site, v, x};
use super::tests::{bytes, check, one};
use crate::reg::{Fpr, Gpr, Reg};
use crate::reloc::AsmCallTarget as CallTarget;

const P: Type = Type::Ptr;

fn retain(kind: InstKind, home: Reg) -> Vec<u8> {
    one(&[P], kind, &[(0, home)], &[]).expect("covered")
}

/// The null and static tests and the add, over `p`.
fn inc_cell(p: X) -> [Insn; 5] {
    let add = add32_mi(Mem::base(p), 1);
    let test = test8_mi(Mem::base_disp(p, 6), 4);
    [
        test_rr(p, p),
        jcc_rel8(Cond::E, (test.len() + 2 + add.len()) as i8),
        test,
        jcc_rel8(Cond::Ne, add.len() as i8),
        add,
    ]
}

#[test]
fn a_retain_skips_null_and_static_cells() {
    let got = retain(InstKind::RcInc(v(0)), g(Gpr::RDI));
    let gas = [
        0x48, 0x85, 0xFF, 0x74, 0x09, 0xF6, 0x47, 0x06, 0x04, 0x75, 0x03, 0x83, 0x07, 0x01,
    ];
    check(&got, &inc_cell(X::Rdi), &gas);
    // r12 as a base takes a SIB byte
    let got = retain(InstKind::RcInc(v(0)), g(Gpr::R12));
    let gas = [
        0x4D, 0x85, 0xE4, 0x74, 0x0D, 0x41, 0xF6, 0x44, 0x24, 0x06, 0x04, 0x75, 0x05, 0x41, 0x83,
        0x04, 0x24, 0x01,
    ];
    check(&got, &inc_cell(X::R12), &gas);
    let got = retain(InstKind::RcInc(v(0)), Reg::SpillGpr(8));
    let mut want = vec![mov_rm(X::Rax, Mem::base_disp(X::Rsp, 8))];
    want.extend(inc_cell(X::Rax));
    let gas = [
        0x48, 0x8B, 0x44, 0x24, 0x08, 0x48, 0x85, 0xC0, 0x74, 0x09, 0xF6, 0x40, 0x06, 0x04, 0x75,
        0x03, 0x83, 0x00, 0x01,
    ];
    check(&got, &want, &gas);
    // null has nothing to retain
    let got = retain(InstKind::RcInc(Operand::ConstPtrNull), g(Gpr::RDI));
    assert!(got.is_empty());
}

#[test]
fn a_retain_of_an_any_value_skips_immediates() {
    let got = retain(InstKind::RcIncAny(v(0)), g(Gpr::R13));
    let cell = inc_cell(X::R13);
    let mut want = vec![
        mov_rr(X::Rcx, X::R13),
        shr_ri(X::Rcx, 48),
        jcc_rel8(Cond::Ne, (len(&cell) + 7) as i8),
        bt_ri(X::R13, 1),
        jcc_rel8(Cond::B, len(&cell) as i8),
    ];
    want.extend(cell);
    let gas = [
        0x4C, 0x89, 0xE9, 0x48, 0xC1, 0xE9, 0x30, 0x75, 0x18, 0x49, 0x0F, 0xBA, 0xE5, 0x01, 0x72,
        0x11, 0x4D, 0x85, 0xED, 0x74, 0x0C, 0x41, 0xF6, 0x45, 0x06, 0x04, 0x75, 0x05, 0x41, 0x83,
        0x45, 0x00, 0x01,
    ];
    check(&got, &want, &gas);
    // a constant is an immediate or null
    for c in [Operand::ConstI64(5), Operand::ConstPtrNull] {
        assert!(retain(InstKind::RcIncAny(c), g(Gpr::R13)).is_empty());
    }
}

/// The release of a value in `p` up to its slow arm, with the branch
/// displacements LLVM MC gave.
fn release_head(p: X, rel: [i8; 10]) -> Vec<Insn> {
    let tag = Mem::base_disp(p, 4);
    vec![
        mov_rr(X::Rcx, p),
        shr_ri(X::Rcx, 48),
        jcc_rel8(Cond::Ne, rel[0]),
        bt_ri(p, 1),
        jcc_rel8(Cond::B, rel[1]),
        test_rr(p, p),
        jcc_rel8(Cond::E, rel[2]),
        mov_rm(X::Rcx, Mem::base(p)),
        bt_ri(X::Rcx, 50),
        jcc_rel8(Cond::B, rel[3]),
        cmp32_ri(X::Rcx, 1),
        jcc_rel8(Cond::Be, rel[4]),
        bt_ri(X::Rcx, 53),
        jcc_rel8(Cond::B, rel[5]),
        movzx16_rm(X::Rdx, tag),
        test32_rr(X::Rdx, X::Rdx),
        jcc_rel8(Cond::Ne, rel[6]),
        bt_ri(X::Rcx, 48),
        jcc_rel8(Cond::B, rel[7]),
        sub32_mi(Mem::base(p), 1),
        jmp_rel8(rel[8]),
        movzx16_rm(X::Rdx, tag),
        test32_rr(X::Rdx, X::Rdx),
        jcc_rel8(Cond::E, rel[9]),
    ]
}

#[test]
fn a_release_decrements_in_place_and_calls_only_on_its_slow_arm() {
    let saves = [(g(Gpr::R10), 16), (x(Fpr::XMM8), 24)];
    let kind = InstKind::RcDecAny(v(0));
    let (got, relocs) = site(
        &[Type::Any],
        (kind, false),
        &[(0, g(Gpr::R15))],
        &saves,
        &[],
    );
    let rel = [0x61, 0x5A, 0x55, 0x22, 0x26, 0x10, 0x16, 0x0F, 0x29, 0x20];
    let mut want = release_head(X::R15, rel);
    want.extend([
        mov_mr(Mem::base_disp(X::Rsp, 16), X::R10),
        movsd_mx(Mem::base_disp(X::Rsp, 24), Xmm::Xmm8),
        mov_rr(X::Rdi, X::R15),
        call_rel32(),
        mov_rm(X::R10, Mem::base_disp(X::Rsp, 16)),
        movsd_xm(Xmm::Xmm8, Mem::base_disp(X::Rsp, 24)),
    ]);
    let gas = [
        0x4C, 0x89, 0xF9, 0x48, 0xC1, 0xE9, 0x30, 0x75, 0x61, 0x49, 0x0F, 0xBA, 0xE7, 0x01, 0x72,
        0x5A, 0x4D, 0x85, 0xFF, 0x74, 0x55, 0x49, 0x8B, 0x0F, 0x48, 0x0F, 0xBA, 0xE1, 0x32, 0x72,
        0x22, 0x83, 0xF9, 0x01, 0x76, 0x26, 0x48, 0x0F, 0xBA, 0xE1, 0x35, 0x72, 0x10, 0x41, 0x0F,
        0xB7, 0x57, 0x04, 0x85, 0xD2, 0x75, 0x16, 0x48, 0x0F, 0xBA, 0xE1, 0x30, 0x72, 0x0F, 0x41,
        0x83, 0x2F, 0x01, 0xEB, 0x29, 0x41, 0x0F, 0xB7, 0x57, 0x04, 0x85, 0xD2, 0x74, 0x20, 0x4C,
        0x89, 0x54, 0x24, 0x10, 0xF2, 0x44, 0x0F, 0x11, 0x44, 0x24, 0x18, 0x4C, 0x89, 0xFF, 0xE8,
        0xFC, 0xFF, 0xFF, 0xFF, 0x4C, 0x8B, 0x54, 0x24, 0x10, 0xF2, 0x44, 0x0F, 0x10, 0x44, 0x24,
        0x18,
    ];
    check(&got, &want, &gas);
    same(
        &relocs,
        call_site(
            90,
            CallTarget::Extern(crate::reloc::CodeRef::Helper(
                crate::reloc::CodegenHelper::Drop,
            )),
        ),
    );

    // an operand already in rdi is not moved there
    let kind = InstKind::RcDecAny(v(0));
    let (got, _) = site(&[Type::Any], (kind, false), &[(0, g(Gpr::RDI))], &[], &[]);
    let head = bytes(&release_head(X::Rdi, [0; 10]));
    assert_eq!(got.len(), head.len() + call_rel32().len());
    assert_eq!(&got[head.len()..head.len() + 1], &[0xE8]);

    // a constant releases nothing
    let kind = InstKind::RcDecAny(Operand::ConstI64(5));
    let (got, relocs) = site(&[Type::Any], (kind, false), &[], &saves, &[]);
    assert!(got.is_empty() && relocs.is_empty());
}

#[test]
fn a_release_whose_slow_arm_is_long_takes_rel32_branches() {
    let saves: Vec<(Reg, u32)> = (0..12)
        .map(|i| (x(Fpr::new(i as u8 + 1)), 256 + 8 * i))
        .collect();
    let kind = InstKind::RcDecAny(v(0));
    let (got, relocs) = site(
        &[Type::Any],
        (kind, false),
        &[(0, g(Gpr::RSI))],
        &saves,
        &[],
    );
    // mov rcx, rsi ; shr rcx, 48, then `jne rel32` to the end
    let head = bytes(&[mov_rr(X::Rcx, X::Rsi), shr_ri(X::Rcx, 48)]);
    assert_eq!(&got[..head.len()], head.as_slice());
    let jne = jcc_rel32(Cond::Ne);
    assert_eq!(&got[7..9], &jne.as_bytes()[..2]);
    let rel = i32::from_le_bytes(got[9..13].try_into().unwrap());
    assert_eq!(13 + rel as usize, got.len());
    assert_eq!(relocs.len(), 1);
}
