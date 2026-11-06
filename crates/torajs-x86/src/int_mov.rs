//! Integer moves, loads, stores and `lea`.

use crate::insn::{Builder, Insn};
use crate::mem::{Mem, Op, Rm, encode, op, rm, rr};
use crate::reg::Gpr;

/// `mov dst, src`, 64-bit. `REX.W + 89 /r` MOV r/m64, r64.
pub const fn mov_rr(dst: Gpr, src: Gpr) -> Insn {
    rr(op(true, &[0x89]), src, dst)
}

/// `mov dst32, src32`, zero-extending into the upper half of `dst`.
/// `89 /r` MOV r/m32, r32.
pub const fn mov32_rr(dst: Gpr, src: Gpr) -> Insn {
    rr(op(false, &[0x89]), src, dst)
}

/// `mov dst32, imm32`: `dst` becomes `imm` zero-extended, in 5 bytes
/// (6 for r8..r15). `B8+rd id` MOV r32, imm32.
pub const fn mov32_ri(dst: Gpr, imm: u32) -> Insn {
    let mut b = Builder::new();
    b.rex(false, false, false, dst.ext(), false);
    b.byte(0xB8 | dst.low3());
    b.imm32(imm);
    b.finish()
}

/// `mov dst, imm32`: `dst` becomes `imm` sign-extended, in 7 bytes.
/// `REX.W + C7 /0 id` MOV r/m64, imm32.
pub const fn mov_ri32(dst: Gpr, imm: i32) -> Insn {
    let mut b = encode(op(true, &[0xC7]), 0, Rm::Reg(dst.enc()));
    b.imm32(imm as u32);
    b.finish()
}

/// `movabs dst, imm64`, in 10 bytes. `REX.W + B8+rd io` MOV r64, imm64.
pub const fn movabs(dst: Gpr, imm: u64) -> Insn {
    let mut b = Builder::new();
    b.rex(true, false, false, dst.ext(), false);
    b.byte(0xB8 | dst.low3());
    b.imm64(imm);
    b.finish()
}

/// `mov dst, qword [m]`. `REX.W + 8B /r` MOV r64, r/m64.
pub const fn mov_rm(dst: Gpr, m: Mem) -> Insn {
    rm(op(true, &[0x8B]), dst, m)
}

/// `mov qword [m], src`. `REX.W + 89 /r` MOV r/m64, r64.
pub const fn mov_mr(m: Mem, src: Gpr) -> Insn {
    rm(op(true, &[0x89]), src, m)
}

/// `mov dst32, dword [m]`, zero-extending into the upper half of `dst`.
/// `8B /r` MOV r32, r/m32.
pub const fn mov32_rm(dst: Gpr, m: Mem) -> Insn {
    rm(op(false, &[0x8B]), dst, m)
}

/// `mov dword [m], src32`. `89 /r` MOV r/m32, r32.
pub const fn mov32_mr(m: Mem, src: Gpr) -> Insn {
    rm(op(false, &[0x89]), src, m)
}

/// `lea dst, [m]`: the address of `m`. `REX.W + 8D /r` LEA r64, m.
pub const fn lea_rm(dst: Gpr, m: Mem) -> Insn {
    rm(op(true, &[0x8D]), dst, m)
}

/// `mov qword [m], imm32`, sign-extended. `REX.W + C7 /0 id`
/// MOV r/m64, imm32.
pub const fn mov_mi32(m: Mem, imm: i32) -> Insn {
    let mut b = encode(op(true, &[0xC7]), 0, Rm::Mem(m));
    b.imm32(imm as u32);
    b.finish()
}

/// `mov dword [m], imm32`. `C7 /0 id` MOV r/m32, imm32.
pub const fn mov32_mi(m: Mem, imm: u32) -> Insn {
    let mut b = encode(op(false, &[0xC7]), 0, Rm::Mem(m));
    b.imm32(imm);
    b.finish()
}

/// `mov word [m], src16`. `66 89 /r` MOV r/m16, r16.
pub const fn mov16_mr(m: Mem, src: Gpr) -> Insn {
    let op = Op {
        prefix: 0x66,
        w: false,
        byte_rex: false,
        opcode: &[0x89],
    };
    rm(op, src, m)
}

/// `mov byte [m], src8`. `88 /r` MOV r/m8, r8; `REX + 88 /r` for
/// spl / bpl / sil / dil, which without REX would mean ah / ch / dh /
/// bh.
pub const fn mov8_mr(m: Mem, src: Gpr) -> Insn {
    let op = Op {
        prefix: 0,
        w: false,
        byte_rex: src.byte_needs_rex(),
        opcode: &[0x88],
    };
    rm(op, src, m)
}

/// `movzx dst32, byte [m]`, zero-extending to all 64 bits of `dst`.
/// `0F B6 /r` MOVZX r32, r/m8.
pub const fn movzx8_rm(dst: Gpr, m: Mem) -> Insn {
    rm(op(false, &[0x0F, 0xB6]), dst, m)
}

/// `movzx dst32, src8`, zero-extending to all 64 bits of `dst`.
/// `0F B6 /r` MOVZX r32, r/m8; `REX + 0F B6 /r` for a source of spl /
/// bpl / sil / dil.
pub const fn movzx8_rr(dst: Gpr, src: Gpr) -> Insn {
    let op = Op {
        prefix: 0,
        w: false,
        byte_rex: src.byte_needs_rex(),
        opcode: &[0x0F, 0xB6],
    };
    rr(op, dst, src)
}

/// `movzx dst32, word [m]`, zero-extending to all 64 bits of `dst`.
/// `0F B7 /r` MOVZX r32, r/m16.
pub const fn movzx16_rm(dst: Gpr, m: Mem) -> Insn {
    rm(op(false, &[0x0F, 0xB7]), dst, m)
}

/// `movsxd dst, src32`: the low half of `src`, sign-extended.
/// `REX.W + 63 /r` MOVSXD r64, r/m32.
pub const fn movsxd_rr(dst: Gpr, src: Gpr) -> Insn {
    rr(op(true, &[0x63]), dst, src)
}

/// `movsxd dst, dword [m]`. `REX.W + 63 /r` MOVSXD r64, r/m32.
pub const fn movsxd_rm(dst: Gpr, m: Mem) -> Insn {
    rm(op(true, &[0x63]), dst, m)
}

/// `xchg a, b`, 64-bit. `REX.W + 87 /r` XCHG r/m64, r64, with `b` in
/// the reg field; the one-byte `90+rd` form an assembler picks when
/// one operand is rax is not used.
pub const fn xchg_rr(a: Gpr, b: Gpr) -> Insn {
    rr(op(true, &[0x87]), b, a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reg::Gpr::*;
    use crate::reg::{Index, Scale};

    #[test]
    fn mov_rr_matrix() {
        for dst in Gpr::ALL {
            for src in Gpr::ALL {
                let rex = 0x48 | (src.ext() as u8) << 2 | dst.ext() as u8;
                let modrm = 0xC0 | src.low3() << 3 | dst.low3();
                assert_eq!(mov_rr(dst, src).as_bytes(), [rex, 0x89, modrm]);
            }
        }
        assert_eq!(mov_rr(Rax, Rcx).as_bytes(), [0x48, 0x89, 0xC8]);
        assert_eq!(mov_rr(R15, Rsp).as_bytes(), [0x49, 0x89, 0xE7]);
    }

    #[test]
    fn xchg_rr_puts_the_second_operand_in_the_reg_field() {
        assert_eq!(xchg_rr(Rdi, Rsi).as_bytes(), [0x48, 0x87, 0xF7]);
        assert_eq!(xchg_rr(R8, R9).as_bytes(), [0x4D, 0x87, 0xC8]);
        assert_eq!(xchg_rr(Rsi, R9).as_bytes(), [0x4C, 0x87, 0xCE]);
    }

    #[test]
    fn mov32_rr_has_rex_only_for_r8_and_up() {
        assert_eq!(mov32_rr(Rax, Rcx).as_bytes(), [0x89, 0xC8]);
        assert_eq!(mov32_rr(R8, Rsi).as_bytes(), [0x41, 0x89, 0xF0]);
        assert_eq!(mov32_rr(Rdi, R11).as_bytes(), [0x44, 0x89, 0xDF]);
    }

    #[test]
    fn immediate_moves() {
        assert_eq!(
            mov32_ri(Rax, u32::MAX).as_bytes(),
            [0xB8, 0xFF, 0xFF, 0xFF, 0xFF]
        );
        assert_eq!(
            mov32_ri(R12, 0x1234_5678).as_bytes(),
            [0x41, 0xBC, 0x78, 0x56, 0x34, 0x12]
        );
        assert_eq!(
            mov_ri32(Rax, -1).as_bytes(),
            [0x48, 0xC7, 0xC0, 0xFF, 0xFF, 0xFF, 0xFF]
        );
        assert_eq!(
            mov_ri32(R9, 0x80).as_bytes(),
            [0x49, 0xC7, 0xC1, 0x80, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            movabs(Rax, 0x1234_5678_9ABC_DEF0).as_bytes(),
            [0x48, 0xB8, 0xF0, 0xDE, 0xBC, 0x9A, 0x78, 0x56, 0x34, 0x12]
        );
        assert_eq!(
            movabs(R15, 1).as_bytes(),
            [0x49, 0xBF, 1, 0, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn loads_and_stores() {
        let m = Mem::base_disp(Rdi, 8);
        assert_eq!(mov_rm(Rax, m).as_bytes(), [0x48, 0x8B, 0x47, 0x08]);
        assert_eq!(mov_mr(m, R10).as_bytes(), [0x4C, 0x89, 0x57, 0x08]);
        assert_eq!(mov32_rm(Rax, m).as_bytes(), [0x8B, 0x47, 0x08]);
        assert_eq!(
            mov32_mr(Mem::base(R13), Rcx).as_bytes(),
            [0x41, 0x89, 0x4D, 0x00]
        );
        let i = mov_mr(Mem::rip(0), Rdx);
        assert_eq!(i.as_bytes(), [0x48, 0x89, 0x15, 0xFC, 0xFF, 0xFF, 0xFF]);
        assert_eq!(i.rel32_at(), Some(3));
    }

    #[test]
    fn lea_forms() {
        let x = Index::new(Rcx).unwrap();
        assert_eq!(
            lea_rm(Rax, Mem::base_index(Rdx, x, Scale::X8, 0)).as_bytes(),
            [0x48, 0x8D, 0x04, 0xCA]
        );
        assert_eq!(
            lea_rm(R11, Mem::base_disp(R11, 1)).as_bytes(),
            [0x4D, 0x8D, 0x5B, 0x01]
        );
        let i = lea_rm(Rdi, Mem::rip(0));
        assert_eq!(i.as_bytes(), [0x48, 0x8D, 0x3D, 0xFC, 0xFF, 0xFF, 0xFF]);
        assert_eq!((i.rel32_at(), i.rel32_addend()), (Some(3), Some(-4)));
    }

    #[test]
    fn immediate_stores_carry_the_immediate_after_the_rip_field() {
        let i = mov_mi32(Mem::rip(0), 5);
        assert_eq!(
            i.as_bytes(),
            [
                0x48, 0xC7, 0x05, 0xF8, 0xFF, 0xFF, 0xFF, 0x05, 0x00, 0x00, 0x00
            ]
        );
        assert_eq!((i.rel32_at(), i.rel32_addend()), (Some(3), Some(-8)));
        assert_eq!(
            mov32_mi(Mem::base(Rbx), 0xDEAD_BEEF).as_bytes(),
            [0xC7, 0x03, 0xEF, 0xBE, 0xAD, 0xDE]
        );
        assert_eq!(
            mov32_mi(Mem::base_disp(R12, 0x80), 1).as_bytes(),
            [
                0x41, 0xC7, 0x84, 0x24, 0x80, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00
            ]
        );
    }

    #[test]
    fn byte_stores_need_rex_for_spl_bpl_sil_dil() {
        let at_rax = |src| mov8_mr(Mem::base(Rax), src);
        assert_eq!(at_rax(Rax).as_bytes(), [0x88, 0x00]);
        assert_eq!(at_rax(Rcx).as_bytes(), [0x88, 0x08]);
        assert_eq!(at_rax(Rdx).as_bytes(), [0x88, 0x10]);
        assert_eq!(at_rax(Rbx).as_bytes(), [0x88, 0x18]);
        assert_eq!(at_rax(Rsp).as_bytes(), [0x40, 0x88, 0x20]);
        assert_eq!(at_rax(Rbp).as_bytes(), [0x40, 0x88, 0x28]);
        assert_eq!(at_rax(Rsi).as_bytes(), [0x40, 0x88, 0x30]);
        assert_eq!(at_rax(Rdi).as_bytes(), [0x40, 0x88, 0x38]);
        assert_eq!(at_rax(R9).as_bytes(), [0x44, 0x88, 0x08]);
        assert_eq!(
            mov16_mr(Mem::base_disp(Rdi, 2), R9).as_bytes(),
            [0x66, 0x44, 0x89, 0x4F, 0x02]
        );
    }

    #[test]
    fn widening_loads() {
        assert_eq!(
            movzx8_rm(Rax, Mem::base(Rcx)).as_bytes(),
            [0x0F, 0xB6, 0x01]
        );
        let r11_rax = Mem::base_index(R11, Index::new(Rax).unwrap(), Scale::X1, 0);
        assert_eq!(
            movzx8_rm(R10, r11_rax).as_bytes(),
            [0x45, 0x0F, 0xB6, 0x14, 0x03]
        );
        assert_eq!(
            movzx16_rm(Rdx, Mem::base_disp(Rsp, 4)).as_bytes(),
            [0x0F, 0xB7, 0x54, 0x24, 0x04]
        );
        assert_eq!(movzx8_rr(Rax, Rcx).as_bytes(), [0x0F, 0xB6, 0xC1]);
        assert_eq!(movzx8_rr(Rsi, Rsi).as_bytes(), [0x40, 0x0F, 0xB6, 0xF6]);
        assert_eq!(movzx8_rr(Rdi, Rax).as_bytes(), [0x0F, 0xB6, 0xF8]);
        assert_eq!(movzx8_rr(R10, R10).as_bytes(), [0x45, 0x0F, 0xB6, 0xD2]);
        assert_eq!(movzx8_rr(R8, Rdi).as_bytes(), [0x44, 0x0F, 0xB6, 0xC7]);
        assert_eq!(movsxd_rr(Rax, Rcx).as_bytes(), [0x48, 0x63, 0xC1]);
        assert_eq!(movsxd_rr(R8, R15).as_bytes(), [0x4D, 0x63, 0xC7]);
        assert_eq!(
            movsxd_rm(Rax, Mem::base_disp(Rbp, -8)).as_bytes(),
            [0x48, 0x63, 0x45, 0xF8]
        );
    }
}
