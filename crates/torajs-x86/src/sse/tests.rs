use super::*;
use crate::reg::Gpr::*;
use crate::reg::Xmm::*;

#[test]
fn movsd_forms() {
    assert_eq!(
        movsd_xm(Xmm0, Mem::base(Rax)).as_bytes(),
        [0xF2, 0x0F, 0x10, 0x00]
    );
    assert_eq!(
        movsd_xm(Xmm9, Mem::base_disp(Rsp, 8)).as_bytes(),
        [0xF2, 0x44, 0x0F, 0x10, 0x4C, 0x24, 0x08]
    );
    let i = movsd_xm(Xmm1, Mem::rip(0));
    assert_eq!(
        i.as_bytes(),
        [0xF2, 0x0F, 0x10, 0x0D, 0xFC, 0xFF, 0xFF, 0xFF]
    );
    assert_eq!((i.rel32_at(), i.rel32_addend()), (Some(4), Some(-4)));
    assert_eq!(
        movsd_mx(Mem::base(R13), Xmm15).as_bytes(),
        [0xF2, 0x45, 0x0F, 0x11, 0x7D, 0x00]
    );
    // REX.R, REX.X and REX.B together, with the r13 base's forced disp8
    let ix = crate::reg::Index::new(R12).unwrap();
    assert_eq!(
        movsd_xm(Xmm15, Mem::base_index(R13, ix, crate::reg::Scale::X8, 0)).as_bytes(),
        [0xF2, 0x47, 0x0F, 0x10, 0x7C, 0xE5, 0x00]
    );
    // the 66 prefix ahead of REX, rip-relative
    let i = andpd_xm(Xmm9, Mem::rip(0));
    assert_eq!(
        i.as_bytes(),
        [0x66, 0x44, 0x0F, 0x54, 0x0D, 0xFC, 0xFF, 0xFF, 0xFF]
    );
    assert_eq!((i.rel32_at(), i.rel32_addend()), (Some(5), Some(-4)));
    assert_eq!(movsd_xx(Xmm1, Xmm2).as_bytes(), [0xF2, 0x0F, 0x10, 0xCA]);
    assert_eq!(
        movapd_xx(Xmm8, Xmm0).as_bytes(),
        [0x66, 0x44, 0x0F, 0x28, 0xC0]
    );
}

#[test]
fn movq_between_files() {
    assert_eq!(
        movq_xr(Xmm0, Rax).as_bytes(),
        [0x66, 0x48, 0x0F, 0x6E, 0xC0]
    );
    assert_eq!(
        movq_xr(Xmm10, R11).as_bytes(),
        [0x66, 0x4D, 0x0F, 0x6E, 0xD3]
    );
    assert_eq!(
        movq_rx(Rcx, Xmm3).as_bytes(),
        [0x66, 0x48, 0x0F, 0x7E, 0xD9]
    );
    assert_eq!(
        movq_rx(R8, Xmm12).as_bytes(),
        [0x66, 0x4D, 0x0F, 0x7E, 0xE0]
    );
}

#[test]
fn arithmetic() {
    assert_eq!(addsd_xx(Xmm0, Xmm1).as_bytes(), [0xF2, 0x0F, 0x58, 0xC1]);
    assert_eq!(
        addsd_xm(Xmm2, Mem::base(Rdi)).as_bytes(),
        [0xF2, 0x0F, 0x58, 0x17]
    );
    assert_eq!(
        subsd_xx(Xmm8, Xmm9).as_bytes(),
        [0xF2, 0x45, 0x0F, 0x5C, 0xC1]
    );
    assert_eq!(
        subsd_xm(Xmm0, Mem::base_disp(Rbp, -8)).as_bytes(),
        [0xF2, 0x0F, 0x5C, 0x45, 0xF8]
    );
    assert_eq!(mulsd_xx(Xmm3, Xmm4).as_bytes(), [0xF2, 0x0F, 0x59, 0xDC]);
    assert_eq!(
        mulsd_xm(Xmm11, Mem::base(R12)).as_bytes(),
        [0xF2, 0x45, 0x0F, 0x59, 0x1C, 0x24]
    );
    assert_eq!(
        divsd_xx(Xmm7, Xmm15).as_bytes(),
        [0xF2, 0x41, 0x0F, 0x5E, 0xFF]
    );
    assert_eq!(
        divsd_xm(Xmm1, Mem::base(Rax)).as_bytes(),
        [0xF2, 0x0F, 0x5E, 0x08]
    );
    assert_eq!(sqrtsd_xx(Xmm0, Xmm0).as_bytes(), [0xF2, 0x0F, 0x51, 0xC0]);
    let i = sqrtsd_xm(Xmm5, Mem::rip(8));
    assert_eq!(
        i.as_bytes(),
        [0xF2, 0x0F, 0x51, 0x2D, 0x04, 0x00, 0x00, 0x00]
    );
}

#[test]
fn compare_and_convert() {
    assert_eq!(ucomisd_xx(Xmm0, Xmm1).as_bytes(), [0x66, 0x0F, 0x2E, 0xC1]);
    assert_eq!(
        ucomisd_xm(Xmm14, Mem::base(Rbx)).as_bytes(),
        [0x66, 0x44, 0x0F, 0x2E, 0x33]
    );
    assert_eq!(
        cvttsd2si_rx(Rax, Xmm1).as_bytes(),
        [0xF2, 0x48, 0x0F, 0x2C, 0xC1]
    );
    assert_eq!(
        cvttsd2si32_rx(R9, Xmm10).as_bytes(),
        [0xF2, 0x45, 0x0F, 0x2C, 0xCA]
    );
    assert_eq!(
        cvtsi2sd_xr(Xmm0, Rax).as_bytes(),
        [0xF2, 0x48, 0x0F, 0x2A, 0xC0]
    );
    assert_eq!(
        cvtsi2sd32_xr(Xmm2, Rdx).as_bytes(),
        [0xF2, 0x0F, 0x2A, 0xD2]
    );
    assert_eq!(
        cvtsi2sd32_xr(Xmm8, R15).as_bytes(),
        [0xF2, 0x45, 0x0F, 0x2A, 0xC7]
    );
}

#[test]
fn rounding() {
    assert_eq!(
        roundsd_xxi(Xmm1, Xmm2, Round::Floor).as_bytes(),
        [0x66, 0x0F, 0x3A, 0x0B, 0xCA, 0x09]
    );
    assert_eq!(
        roundsd_xxi(Xmm9, Xmm0, Round::Trunc).as_bytes(),
        [0x66, 0x44, 0x0F, 0x3A, 0x0B, 0xC8, 0x0B]
    );
    let modes = [
        Round::Nearest,
        Round::Floor,
        Round::Ceil,
        Round::Trunc,
        Round::Current,
        Round::CurrentQuiet,
    ];
    assert_eq!(modes.map(|m| m as u8), [8, 9, 10, 11, 4, 12]);
}

#[test]
fn bitwise() {
    assert_eq!(andpd_xx(Xmm0, Xmm1).as_bytes(), [0x66, 0x0F, 0x54, 0xC1]);
    let i = andpd_xm(Xmm0, Mem::rip(0));
    assert_eq!(
        i.as_bytes(),
        [0x66, 0x0F, 0x54, 0x05, 0xFC, 0xFF, 0xFF, 0xFF]
    );
    assert_eq!(
        andnpd_xx(Xmm2, Xmm13).as_bytes(),
        [0x66, 0x41, 0x0F, 0x55, 0xD5]
    );
    assert_eq!(
        andnpd_xm(Xmm2, Mem::base(Rsi)).as_bytes(),
        [0x66, 0x0F, 0x55, 0x16]
    );
    assert_eq!(orpd_xx(Xmm3, Xmm3).as_bytes(), [0x66, 0x0F, 0x56, 0xDB]);
    assert_eq!(
        orpd_xm(Xmm12, Mem::base_disp(Rcx, 16)).as_bytes(),
        [0x66, 0x44, 0x0F, 0x56, 0x61, 0x10]
    );
    assert_eq!(
        xorpd_xx(Xmm15, Xmm15).as_bytes(),
        [0x66, 0x45, 0x0F, 0x57, 0xFF]
    );
    assert_eq!(
        xorpd_xm(Xmm0, Mem::base(Rax)).as_bytes(),
        [0x66, 0x0F, 0x57, 0x00]
    );
}
