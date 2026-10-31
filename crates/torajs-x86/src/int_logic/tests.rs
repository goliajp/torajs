use super::*;
use crate::reg::Gpr::*;

#[test]
fn and_forms() {
    assert_eq!(and_rr(Rax, Rcx).as_bytes(), [0x48, 0x21, 0xC8]);
    assert_eq!(and32_rr(R8, R9).as_bytes(), [0x45, 0x21, 0xC8]);
    assert_eq!(
        and_ri(Rax, 0xFF).as_bytes(),
        [0x48, 0x25, 0xFF, 0x00, 0x00, 0x00]
    );
    assert_eq!(and_ri(Rdi, -16).as_bytes(), [0x48, 0x83, 0xE7, 0xF0]);
    assert_eq!(
        and32_ri(Rcx, 0xFFFF).as_bytes(),
        [0x81, 0xE1, 0xFF, 0xFF, 0x00, 0x00]
    );
    assert_eq!(and_rm(Rax, Mem::base(Rdi)).as_bytes(), [0x48, 0x23, 0x07]);
    assert_eq!(
        and32_rm(Rax, Mem::base_disp(Rsp, 4)).as_bytes(),
        [0x23, 0x44, 0x24, 0x04]
    );
    assert_eq!(and_mr(Mem::base(Rax), Rdx).as_bytes(), [0x48, 0x21, 0x10]);
    assert_eq!(and32_mr(Mem::base(Rbx), Rax).as_bytes(), [0x21, 0x03]);
}

#[test]
fn or_forms() {
    assert_eq!(or_rr(Rax, Rcx).as_bytes(), [0x48, 0x09, 0xC8]);
    assert_eq!(or32_rr(Rdx, Rbx).as_bytes(), [0x09, 0xDA]);
    assert_eq!(or_ri(R12, 1).as_bytes(), [0x49, 0x83, 0xCC, 0x01]);
    assert_eq!(
        or32_ri(Rax, 0x100).as_bytes(),
        [0x0D, 0x00, 0x01, 0x00, 0x00]
    );
    let i = or_rm(R15, Mem::rip(0));
    assert_eq!(i.as_bytes(), [0x4C, 0x0B, 0x3D, 0xFC, 0xFF, 0xFF, 0xFF]);
    assert_eq!(i.rel32_at(), Some(3));
    assert_eq!(or32_rm(Rcx, Mem::base(R8)).as_bytes(), [0x41, 0x0B, 0x08]);
    assert_eq!(
        or_mr(Mem::base_disp(Rbp, 16), R10).as_bytes(),
        [0x4C, 0x09, 0x55, 0x10]
    );
    assert_eq!(or32_mr(Mem::base(Rsi), Rdi).as_bytes(), [0x09, 0x3E]);
}

#[test]
fn xor_forms() {
    assert_eq!(xor32_rr(Rax, Rax).as_bytes(), [0x31, 0xC0]);
    assert_eq!(xor_rr(R13, R13).as_bytes(), [0x4D, 0x31, 0xED]);
    assert_eq!(xor_ri(Rax, -1).as_bytes(), [0x48, 0x83, 0xF0, 0xFF]);
    assert_eq!(
        xor32_ri(Rsi, i32::MIN).as_bytes(),
        [0x81, 0xF6, 0x00, 0x00, 0x00, 0x80]
    );
    assert_eq!(xor_rm(Rax, Mem::base(Rcx)).as_bytes(), [0x48, 0x33, 0x01]);
    assert_eq!(xor32_rm(R9, Mem::base(Rax)).as_bytes(), [0x44, 0x33, 0x08]);
    assert_eq!(xor_mr(Mem::base(Rcx), Rax).as_bytes(), [0x48, 0x31, 0x01]);
    assert_eq!(xor32_mr(Mem::base(Rdx), Rbx).as_bytes(), [0x31, 0x1A]);
}

#[test]
fn not_forms() {
    assert_eq!(not_r(Rax).as_bytes(), [0x48, 0xF7, 0xD0]);
    assert_eq!(not32_r(R9).as_bytes(), [0x41, 0xF7, 0xD1]);
}

#[test]
fn shifts_by_one_take_the_short_form() {
    assert_eq!(shl_ri(Rax, 1).as_bytes(), [0x48, 0xD1, 0xE0]);
    assert_eq!(shl_ri(Rax, 3).as_bytes(), [0x48, 0xC1, 0xE0, 0x03]);
    assert_eq!(shl32_ri(R8, 31).as_bytes(), [0x41, 0xC1, 0xE0, 0x1F]);
    assert_eq!(shl_rcl(Rdx).as_bytes(), [0x48, 0xD3, 0xE2]);
    assert_eq!(shl32_rcl(Rax).as_bytes(), [0xD3, 0xE0]);
    assert_eq!(shr_ri(Rcx, 63).as_bytes(), [0x48, 0xC1, 0xE9, 0x3F]);
    assert_eq!(shr32_ri(Rax, 1).as_bytes(), [0xD1, 0xE8]);
    assert_eq!(shr_rcl(R15).as_bytes(), [0x49, 0xD3, 0xEF]);
    assert_eq!(shr32_rcl(Rsi).as_bytes(), [0xD3, 0xEE]);
    assert_eq!(sar_ri(Rax, 63).as_bytes(), [0x48, 0xC1, 0xF8, 0x3F]);
    assert_eq!(sar32_ri(Rdx, 1).as_bytes(), [0xD1, 0xFA]);
    assert_eq!(sar_rcl(Rbx).as_bytes(), [0x48, 0xD3, 0xFB]);
    assert_eq!(sar32_rcl(R10).as_bytes(), [0x41, 0xD3, 0xFA]);
}

#[test]
fn bit_scans_and_counts() {
    assert_eq!(bsf_rr(Rax, Rcx).as_bytes(), [0x48, 0x0F, 0xBC, 0xC1]);
    assert_eq!(bsf32_rr(R8, Rax).as_bytes(), [0x44, 0x0F, 0xBC, 0xC0]);
    assert_eq!(bsr_rr(Rdx, R9).as_bytes(), [0x49, 0x0F, 0xBD, 0xD1]);
    assert_eq!(bsr32_rr(Rax, Rax).as_bytes(), [0x0F, 0xBD, 0xC0]);
    // the mandatory F3 goes before REX
    assert_eq!(
        popcnt_rr(Rax, Rcx).as_bytes(),
        [0xF3, 0x48, 0x0F, 0xB8, 0xC1]
    );
    assert_eq!(
        popcnt32_rr(R10, Rdi).as_bytes(),
        [0xF3, 0x44, 0x0F, 0xB8, 0xD7]
    );
    assert_eq!(bt_ri(Rax, 5).as_bytes(), [0x48, 0x0F, 0xBA, 0xE0, 0x05]);
    assert_eq!(bt32_ri(R11, 31).as_bytes(), [0x41, 0x0F, 0xBA, 0xE3, 0x1F]);
}

#[test]
fn setcc_matrix() {
    for c in Cond::ALL {
        for g in Gpr::ALL {
            let tail = [0x0F, 0x90 | c.code(), 0xC0 | g.low3()];
            let i = setcc8_r(c, g);
            if g.ext() {
                assert_eq!(i.as_bytes()[0], 0x41);
                assert_eq!(i.as_bytes()[1..], tail);
            } else if g.byte_needs_rex() {
                assert_eq!(i.as_bytes()[0], 0x40);
                assert_eq!(i.as_bytes()[1..], tail);
            } else {
                assert_eq!(i.as_bytes(), tail);
            }
        }
    }
    assert_eq!(setcc8_r(Cond::E, Rax).as_bytes(), [0x0F, 0x94, 0xC0]);
    assert_eq!(setcc8_r(Cond::Ne, Rsi).as_bytes(), [0x40, 0x0F, 0x95, 0xC6]);
    assert_eq!(setcc8_r(Cond::L, R9).as_bytes(), [0x41, 0x0F, 0x9C, 0xC1]);
}

#[test]
fn cmovcc_forms() {
    for c in Cond::ALL {
        let i = cmovcc_rr(c, Rax, Rcx);
        assert_eq!(i.as_bytes(), [0x48, 0x0F, 0x40 | c.code(), 0xC1]);
    }
    assert_eq!(
        cmovcc_rr(Cond::E, Rax, Rcx).as_bytes(),
        [0x48, 0x0F, 0x44, 0xC1]
    );
    assert_eq!(
        cmovcc32_rr(Cond::G, R8, R15).as_bytes(),
        [0x45, 0x0F, 0x4F, 0xC7]
    );
    assert_eq!(
        cmovcc_rm(Cond::B, Rax, Mem::base(Rdi)).as_bytes(),
        [0x48, 0x0F, 0x42, 0x07]
    );
    let i = cmovcc32_rm(Cond::Ae, Rdx, Mem::rip(0));
    assert_eq!(i.as_bytes(), [0x0F, 0x43, 0x15, 0xFC, 0xFF, 0xFF, 0xFF]);
    assert_eq!((i.rel32_at(), i.rel32_addend()), (Some(3), Some(-4)));
}
