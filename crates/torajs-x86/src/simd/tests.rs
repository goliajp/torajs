use super::*;
use crate::reg::Gpr::*;
use crate::reg::Index;
use crate::reg::Scale;
use crate::reg::Xmm::*;

#[test]
fn vector_moves() {
    assert_eq!(
        movdqu_xm(Xmm0, Mem::base(Rax)).as_bytes(),
        [0xF3, 0x0F, 0x6F, 0x00]
    );
    let i = movdqu_xm(Xmm8, Mem::rip(0));
    assert_eq!(
        i.as_bytes(),
        [0xF3, 0x44, 0x0F, 0x6F, 0x05, 0xFC, 0xFF, 0xFF, 0xFF]
    );
    assert_eq!((i.rel32_at(), i.rel32_addend()), (Some(5), Some(-4)));
    assert_eq!(
        movdqu_mx(Mem::base_disp(Rsp, 16), Xmm1).as_bytes(),
        [0xF3, 0x0F, 0x7F, 0x4C, 0x24, 0x10]
    );
    assert_eq!(
        movdqa_xm(Xmm2, Mem::base_disp(Rdi, 32)).as_bytes(),
        [0x66, 0x0F, 0x6F, 0x57, 0x20]
    );
    assert_eq!(
        movdqa_mx(Mem::base(R8), Xmm9).as_bytes(),
        [0x66, 0x45, 0x0F, 0x7F, 0x08]
    );
    assert_eq!(
        movaps_mx(Mem::base_disp(Rsp, 32), Xmm6).as_bytes(),
        [0x0F, 0x29, 0x74, 0x24, 0x20]
    );
    assert_eq!(
        movaps_xm(Xmm15, Mem::base_disp(Rsp, 0x90)).as_bytes(),
        [0x44, 0x0F, 0x28, 0xBC, 0x24, 0x90, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        movaps_mx(Mem::base(R13), Xmm8).as_bytes(),
        [0x45, 0x0F, 0x29, 0x45, 0x00]
    );
}

#[test]
fn lane_insert_extract() {
    assert_eq!(
        pinsrq_xri(Xmm1, Rax, 1).as_bytes(),
        [0x66, 0x48, 0x0F, 0x3A, 0x22, 0xC8, 0x01]
    );
    assert_eq!(
        pinsrq_xri(Xmm12, R9, 0).as_bytes(),
        [0x66, 0x4D, 0x0F, 0x3A, 0x22, 0xE1, 0x00]
    );
    assert_eq!(
        pextrq_rxi(Rax, Xmm1, 1).as_bytes(),
        [0x66, 0x48, 0x0F, 0x3A, 0x16, 0xC8, 0x01]
    );
    assert_eq!(
        pextrq_rxi(R10, Xmm3, 0).as_bytes(),
        [0x66, 0x49, 0x0F, 0x3A, 0x16, 0xDA, 0x00]
    );
}

#[test]
fn integer_lanes() {
    let rcx_rdx8 = Mem::base_index(Rcx, Index::new(Rdx).unwrap(), Scale::X8, 0);
    assert_eq!(paddq_xx(Xmm0, Xmm1).as_bytes(), [0x66, 0x0F, 0xD4, 0xC1]);
    assert_eq!(
        paddq_xm(Xmm3, Mem::base(Rbx)).as_bytes(),
        [0x66, 0x0F, 0xD4, 0x1B]
    );
    assert_eq!(
        psubq_xx(Xmm8, Xmm15).as_bytes(),
        [0x66, 0x45, 0x0F, 0xFB, 0xC7]
    );
    assert_eq!(
        psubq_xm(Xmm0, rcx_rdx8).as_bytes(),
        [0x66, 0x0F, 0xFB, 0x04, 0xD1]
    );
    assert_eq!(pand_xx(Xmm2, Xmm3).as_bytes(), [0x66, 0x0F, 0xDB, 0xD3]);
    assert_eq!(
        pand_xm(Xmm4, Mem::base(Rsi)).as_bytes(),
        [0x66, 0x0F, 0xDB, 0x26]
    );
    assert_eq!(pandn_xx(Xmm1, Xmm0).as_bytes(), [0x66, 0x0F, 0xDF, 0xC8]);
    assert_eq!(
        pandn_xm(Xmm1, Mem::base(R9)).as_bytes(),
        [0x66, 0x41, 0x0F, 0xDF, 0x09]
    );
    assert_eq!(por_xx(Xmm5, Xmm6).as_bytes(), [0x66, 0x0F, 0xEB, 0xEE]);
    assert_eq!(
        por_xm(Xmm0, Mem::base(Rbp)).as_bytes(),
        [0x66, 0x0F, 0xEB, 0x45, 0x00]
    );
    assert_eq!(pxor_xx(Xmm0, Xmm0).as_bytes(), [0x66, 0x0F, 0xEF, 0xC0]);
    assert_eq!(
        pxor_xm(Xmm10, Mem::base(Rax)).as_bytes(),
        [0x66, 0x44, 0x0F, 0xEF, 0x10]
    );
}

#[test]
fn lane_compares_and_blend() {
    assert_eq!(
        pcmpeqq_xx(Xmm1, Xmm1).as_bytes(),
        [0x66, 0x0F, 0x38, 0x29, 0xC9]
    );
    assert_eq!(
        pcmpeqq_xm(Xmm0, Mem::base(Rdi)).as_bytes(),
        [0x66, 0x0F, 0x38, 0x29, 0x07]
    );
    assert_eq!(
        pcmpgtq_xx(Xmm2, Xmm9).as_bytes(),
        [0x66, 0x41, 0x0F, 0x38, 0x37, 0xD1]
    );
    assert_eq!(
        pcmpgtq_xm(Xmm11, Mem::base(Rax)).as_bytes(),
        [0x66, 0x44, 0x0F, 0x38, 0x37, 0x18]
    );
    assert_eq!(
        pblendvb_xx(Xmm1, Xmm2).as_bytes(),
        [0x66, 0x0F, 0x38, 0x10, 0xCA]
    );
    assert_eq!(
        pblendvb_xm(Xmm3, Mem::base(Rdx)).as_bytes(),
        [0x66, 0x0F, 0x38, 0x10, 0x1A]
    );
    assert_eq!(
        ptest_xx(Xmm0, Xmm0).as_bytes(),
        [0x66, 0x0F, 0x38, 0x17, 0xC0]
    );
    assert_eq!(
        ptest_xm(Xmm1, Mem::base(Rax)).as_bytes(),
        [0x66, 0x0F, 0x38, 0x17, 0x08]
    );
}

#[test]
fn double_lanes() {
    assert_eq!(addpd_xx(Xmm0, Xmm1).as_bytes(), [0x66, 0x0F, 0x58, 0xC1]);
    assert_eq!(
        addpd_xm(Xmm2, Mem::base(Rax)).as_bytes(),
        [0x66, 0x0F, 0x58, 0x10]
    );
    assert_eq!(subpd_xx(Xmm3, Xmm4).as_bytes(), [0x66, 0x0F, 0x5C, 0xDC]);
    assert_eq!(
        subpd_xm(Xmm0, Mem::base(Rcx)).as_bytes(),
        [0x66, 0x0F, 0x5C, 0x01]
    );
    assert_eq!(
        mulpd_xx(Xmm14, Xmm7).as_bytes(),
        [0x66, 0x44, 0x0F, 0x59, 0xF7]
    );
    assert_eq!(
        mulpd_xm(Xmm1, Mem::base(Rbx)).as_bytes(),
        [0x66, 0x0F, 0x59, 0x0B]
    );
    assert_eq!(
        divpd_xx(Xmm0, Xmm8).as_bytes(),
        [0x66, 0x41, 0x0F, 0x5E, 0xC0]
    );
    assert_eq!(
        divpd_xm(Xmm0, Mem::base(R12)).as_bytes(),
        [0x66, 0x41, 0x0F, 0x5E, 0x04, 0x24]
    );
    assert_eq!(
        cmppd_xxi(Xmm1, Xmm2, FpCmp::Le).as_bytes(),
        [0x66, 0x0F, 0xC2, 0xCA, 0x02]
    );
    assert_eq!(
        cmppd_xxi(Xmm8, Xmm9, FpCmp::Ord).as_bytes(),
        [0x66, 0x45, 0x0F, 0xC2, 0xC1, 0x07]
    );
    assert_eq!(
        roundpd_xxi(Xmm0, Xmm1, Round::Trunc).as_bytes(),
        [0x66, 0x0F, 0x3A, 0x09, 0xC1, 0x0B]
    );
}

#[test]
fn shuffles() {
    assert_eq!(
        punpcklqdq_xx(Xmm0, Xmm0).as_bytes(),
        [0x66, 0x0F, 0x6C, 0xC0]
    );
    assert_eq!(
        punpcklqdq_xm(Xmm15, Mem::base(Rsi)).as_bytes(),
        [0x66, 0x44, 0x0F, 0x6C, 0x3E]
    );
    assert_eq!(
        palignr_xxi(Xmm0, Xmm1, 8).as_bytes(),
        [0x66, 0x0F, 0x3A, 0x0F, 0xC1, 0x08]
    );
    assert_eq!(
        pshufd_xxi(Xmm2, Xmm2, 0x4E).as_bytes(),
        [0x66, 0x0F, 0x70, 0xD2, 0x4E]
    );
    assert_eq!(
        pshufd_xxi(Xmm9, Xmm3, 0x1B).as_bytes(),
        [0x66, 0x44, 0x0F, 0x70, 0xCB, 0x1B]
    );
}

#[test]
fn predicates_are_the_imm8() {
    let all = [
        FpCmp::Eq,
        FpCmp::Lt,
        FpCmp::Le,
        FpCmp::Unord,
        FpCmp::Neq,
        FpCmp::Nlt,
        FpCmp::Nle,
        FpCmp::Ord,
    ];
    assert_eq!(all.map(|p| p as u8), [0, 1, 2, 3, 4, 5, 6, 7]);
}
