//! Integer moves, loads, stores and `lea`.

use crate::insn::{Builder, Insn};
use crate::mem::{Mem, Op, Rm, encode};
use crate::reg::Gpr;

const fn op(w: bool, opcode: &[u8]) -> Op<'_> {
    Op {
        prefix: 0,
        w,
        byte_rex: false,
        opcode,
    }
}

/// `opcode reg, r/m` with a register r/m.
const fn rr(op: Op<'_>, reg: Gpr, rm: Gpr) -> Insn {
    encode(op, reg.enc(), Rm::Reg(rm.enc())).finish()
}

/// `opcode reg, r/m` with a memory r/m.
const fn rm(op: Op<'_>, reg: Gpr, m: Mem) -> Insn {
    encode(op, reg.enc(), Rm::Mem(m)).finish()
}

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
}
