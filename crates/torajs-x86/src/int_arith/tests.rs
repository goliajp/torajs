use super::*;
use crate::reg::Gpr::*;

type Rr = fn(Gpr, Gpr) -> Insn;
type Ri = fn(Gpr, i32) -> Insn;

/// `(digit, 64-bit rr, 32-bit rr, 64-bit ri, 32-bit ri)` per operation.
const GROUP1: [(u8, Rr, Rr, Ri, Ri); 3] = [
    (0, add_rr, add32_rr, add_ri, add32_ri),
    (5, sub_rr, sub32_rr, sub_ri, sub32_ri),
    (7, cmp_rr, cmp32_rr, cmp_ri, cmp32_ri),
];

#[test]
fn group1_rr_matrix() {
    for (digit, rr64, rr32, _, _) in GROUP1 {
        for dst in Gpr::ALL {
            for src in Gpr::ALL {
                let rex = (src.ext() as u8) << 2 | dst.ext() as u8;
                let modrm = 0xC0 | src.low3() << 3 | dst.low3();
                let opc = digit << 3 | 1;
                assert_eq!(rr64(dst, src).as_bytes(), [0x48 | rex, opc, modrm]);
                let short = rr32(dst, src);
                if rex == 0 {
                    assert_eq!(short.as_bytes(), [opc, modrm]);
                } else {
                    assert_eq!(short.as_bytes(), [0x40 | rex, opc, modrm]);
                }
            }
        }
    }
}

#[test]
fn group1_ri_picks_the_shortest_immediate() {
    for (digit, _, _, ri64, ri32) in GROUP1 {
        for dst in Gpr::ALL {
            let rex = 0x48 | dst.ext() as u8;
            let modrm = 0xC0 | digit << 3 | dst.low3();
            for imm in [0, 1, -1, 127, -128] {
                let i = ri64(dst, imm);
                assert_eq!(i.as_bytes(), [rex, 0x83, modrm, imm as u8]);
            }
            for imm in [128, -129, i32::MAX, i32::MIN] {
                let le = imm.to_le_bytes();
                let i = ri64(dst, imm);
                if dst == Rax {
                    let acc = [0x48, digit << 3 | 5, le[0], le[1], le[2], le[3]];
                    assert_eq!(i.as_bytes(), acc);
                    assert_eq!(ri32(dst, imm).as_bytes(), &acc[1..]);
                } else {
                    let full = [rex, 0x81, modrm, le[0], le[1], le[2], le[3]];
                    assert_eq!(i.as_bytes(), full);
                }
            }
        }
    }
}

#[test]
fn add_forms() {
    assert_eq!(add_rr(Rax, Rcx).as_bytes(), [0x48, 0x01, 0xC8]);
    assert_eq!(add32_rr(R8, Rax).as_bytes(), [0x41, 0x01, 0xC0]);
    assert_eq!(add_ri(Rcx, 1).as_bytes(), [0x48, 0x83, 0xC1, 0x01]);
    assert_eq!(
        add_ri(Rax, 0x1000).as_bytes(),
        [0x48, 0x05, 0x00, 0x10, 0x00, 0x00]
    );
    assert_eq!(
        add_ri(R9, 0x1000).as_bytes(),
        [0x49, 0x81, 0xC1, 0x00, 0x10, 0x00, 0x00]
    );
    assert_eq!(
        add32_ri(Rax, 0x1000).as_bytes(),
        [0x05, 0x00, 0x10, 0x00, 0x00]
    );
    assert_eq!(add32_ri(Rdx, -2).as_bytes(), [0x83, 0xC2, 0xFE]);
    let m = Mem::base_disp(Rdi, 8);
    assert_eq!(add_rm(Rax, m).as_bytes(), [0x48, 0x03, 0x47, 0x08]);
    assert_eq!(add32_rm(R11, m).as_bytes(), [0x44, 0x03, 0x5F, 0x08]);
    assert_eq!(
        add_mr(Mem::base(Rsp), R8).as_bytes(),
        [0x4C, 0x01, 0x04, 0x24]
    );
    assert_eq!(add32_mr(Mem::base(Rcx), Rdx).as_bytes(), [0x01, 0x11]);
}

#[test]
fn sub_forms() {
    assert_eq!(sub_rr(Rax, Rcx).as_bytes(), [0x48, 0x29, 0xC8]);
    assert_eq!(sub32_rr(Rbx, R15).as_bytes(), [0x44, 0x29, 0xFB]);
    assert_eq!(sub_ri(Rsp, 16).as_bytes(), [0x48, 0x83, 0xEC, 0x10]);
    assert_eq!(
        sub32_ri(Rax, 256).as_bytes(),
        [0x2D, 0x00, 0x01, 0x00, 0x00]
    );
    assert_eq!(
        sub_rm(R12, Mem::base(Rbp)).as_bytes(),
        [0x4C, 0x2B, 0x65, 0x00]
    );
    assert_eq!(sub32_rm(Rax, Mem::base(Rsi)).as_bytes(), [0x2B, 0x06]);
    assert_eq!(
        sub_mr(Mem::base(R12), Rax).as_bytes(),
        [0x49, 0x29, 0x04, 0x24]
    );
    assert_eq!(sub32_mr(Mem::base(Rax), Rcx).as_bytes(), [0x29, 0x08]);
}

#[test]
fn cmp_forms() {
    assert_eq!(cmp_rr(Rdi, Rsi).as_bytes(), [0x48, 0x39, 0xF7]);
    assert_eq!(cmp32_rr(Rax, Rax).as_bytes(), [0x39, 0xC0]);
    assert_eq!(cmp_ri(Rax, 0).as_bytes(), [0x48, 0x83, 0xF8, 0x00]);
    assert_eq!(
        cmp32_ri(Rax, 1000).as_bytes(),
        [0x3D, 0xE8, 0x03, 0x00, 0x00]
    );
    let i = cmp_rm(Rax, Mem::rip(0));
    assert_eq!(i.as_bytes(), [0x48, 0x3B, 0x05, 0xFC, 0xFF, 0xFF, 0xFF]);
    assert_eq!(cmp32_rm(R8, Mem::base(Rax)).as_bytes(), [0x44, 0x3B, 0x00]);
    assert_eq!(
        cmp_mr(Mem::base_disp(Rbp, -8), Rcx).as_bytes(),
        [0x48, 0x39, 0x4D, 0xF8]
    );
    assert_eq!(cmp32_mr(Mem::base(R9), Rax).as_bytes(), [0x41, 0x39, 0x01]);
}

#[test]
fn cmp_with_a_memory_operand_and_an_immediate() {
    // the imm8 follows the rip field, so the addend is -5, not -4
    let i = cmp_mi(Mem::rip(0), 5);
    assert_eq!(
        i.as_bytes(),
        [0x48, 0x83, 0x3D, 0xFB, 0xFF, 0xFF, 0xFF, 0x05]
    );
    assert_eq!((i.rel32_at(), i.rel32_addend()), (Some(3), Some(-5)));
    let i = cmp32_mi(Mem::rip(0), 0x1000);
    assert_eq!(i.rel32_addend(), Some(-8));
    // a memory operand never takes the accumulator form, even [rax]
    assert_eq!(
        cmp_mi(Mem::base(Rax), 0x1000).as_bytes(),
        [0x48, 0x81, 0x38, 0x00, 0x10, 0x00, 0x00]
    );
    assert_eq!(
        cmp32_mi(Mem::base_disp(Rbx, 4), 0x1000).as_bytes(),
        [0x81, 0x7B, 0x04, 0x00, 0x10, 0x00, 0x00]
    );
}

#[test]
fn test_forms() {
    assert_eq!(test_rr(Rax, Rcx).as_bytes(), [0x48, 0x85, 0xC8]);
    assert_eq!(test32_rr(Rdi, Rdi).as_bytes(), [0x85, 0xFF]);
    assert_eq!(
        test_ri(Rax, 1).as_bytes(),
        [0x48, 0xA9, 0x01, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        test_ri(Rbx, 0x80).as_bytes(),
        [0x48, 0xF7, 0xC3, 0x80, 0x00, 0x00, 0x00]
    );
    assert_eq!(test32_ri(Rax, 7).as_bytes(), [0xA9, 0x07, 0x00, 0x00, 0x00]);
    assert_eq!(
        test32_ri(R10, -1).as_bytes(),
        [0x41, 0xF7, 0xC2, 0xFF, 0xFF, 0xFF, 0xFF]
    );
    assert_eq!(test_mr(Mem::base(Rdi), Rax).as_bytes(), [0x48, 0x85, 0x07]);
    assert_eq!(
        test32_mr(Mem::base(R13), R9).as_bytes(),
        [0x45, 0x85, 0x4D, 0x00]
    );
}

// LLVM MC (`llvm-mc -triple=x86_64 -x86-asm-syntax=intel`) bytes; the
// [r12] and [r13] bases take a SIB byte and a zero disp8
#[test]
fn add_sub_and_test_a_memory_operand_with_an_immediate() {
    assert_eq!(add32_mi(Mem::base(Rdi), 1).as_bytes(), [0x83, 0x07, 0x01]);
    assert_eq!(
        add32_mi(Mem::base(R12), 1).as_bytes(),
        [0x41, 0x83, 0x04, 0x24, 0x01]
    );
    assert_eq!(
        add32_mi(Mem::base(R13), 0x1000).as_bytes(),
        [0x41, 0x81, 0x45, 0x00, 0x00, 0x10, 0x00, 0x00]
    );
    assert_eq!(sub32_mi(Mem::base(Rax), 1).as_bytes(), [0x83, 0x28, 0x01]);
    assert_eq!(
        sub32_mi(Mem::base(R12), 1).as_bytes(),
        [0x41, 0x83, 0x2C, 0x24, 0x01]
    );
    assert_eq!(
        test8_mi(Mem::base_disp(Rdi, 6), 4).as_bytes(),
        [0xF6, 0x47, 0x06, 0x04]
    );
    assert_eq!(
        test8_mi(Mem::base_disp(R12, 6), 4).as_bytes(),
        [0x41, 0xF6, 0x44, 0x24, 0x06, 0x04]
    );
    // the imm8 follows the rip field
    let i = test8_mi(Mem::rip(0), 4);
    assert_eq!(i.as_bytes(), [0xF6, 0x05, 0xFB, 0xFF, 0xFF, 0xFF, 0x04]);
    assert_eq!(i.rel32_addend(), Some(-5));
}

#[test]
fn multiply() {
    assert_eq!(imul_rr(Rax, Rcx).as_bytes(), [0x48, 0x0F, 0xAF, 0xC1]);
    assert_eq!(imul32_rr(R8, R9).as_bytes(), [0x45, 0x0F, 0xAF, 0xC1]);
    assert_eq!(imul_rri(Rax, Rcx, 10).as_bytes(), [0x48, 0x6B, 0xC1, 0x0A]);
    assert_eq!(
        imul_rri(R15, Rax, 1000).as_bytes(),
        [0x4C, 0x69, 0xF8, 0xE8, 0x03, 0x00, 0x00]
    );
    assert_eq!(imul32_rri(Rdx, Rdx, -1).as_bytes(), [0x6B, 0xD2, 0xFF]);
    assert_eq!(
        imul32_rri(Rax, R12, 128).as_bytes(),
        [0x41, 0x69, 0xC4, 0x80, 0x00, 0x00, 0x00]
    );
}

#[test]
fn negate_and_divide() {
    assert_eq!(neg_r(Rax).as_bytes(), [0x48, 0xF7, 0xD8]);
    assert_eq!(neg_r(R11).as_bytes(), [0x49, 0xF7, 0xDB]);
    assert_eq!(neg32_r(Rcx).as_bytes(), [0xF7, 0xD9]);
    assert_eq!(cqo().as_bytes(), [0x48, 0x99]);
    assert_eq!(cdq().as_bytes(), [0x99]);
    assert_eq!(idiv_r(Rcx).as_bytes(), [0x48, 0xF7, 0xF9]);
    assert_eq!(idiv32_r(R8).as_bytes(), [0x41, 0xF7, 0xF8]);
    assert_eq!(div_r(Rbx).as_bytes(), [0x48, 0xF7, 0xF3]);
    assert_eq!(div32_r(Rsi).as_bytes(), [0xF7, 0xF6]);
}
