//! Integer arithmetic: the add / sub / cmp group, `test`, `imul`,
//! `neg`, sign extension into rdx and `div` / `idiv`.

use crate::insn::{Builder, Insn};
use crate::mem::{Mem, Rm, encode, ext_r, op, rm, rr};
use crate::reg::Gpr;

/// `op dst, imm` in immediate group 1 (`83 /digit` and `81 /digit`):
/// `83 ib` when `imm` fits a sign-extended byte, else the one byte
/// shorter accumulator form `digit << 3 | 5` when the operand is rax /
/// eax, else `81 id` (Intel SDM Vol. 2D, Table A-6).
pub(crate) const fn group1_i(digit: u8, w: bool, dst: Rm, imm: i32) -> Insn {
    if imm == imm as i8 as i32 {
        let mut b = encode(op(w, &[0x83]), digit, dst);
        b.byte(imm as u8);
        b.finish()
    } else if let Rm::Reg(0) = dst {
        let mut b = Builder::new();
        b.rex(w, false, false, false, false);
        b.byte(digit << 3 | 0x05);
        b.imm32(imm as u32);
        b.finish()
    } else {
        let mut b = encode(op(w, &[0x81]), digit, dst);
        b.imm32(imm as u32);
        b.finish()
    }
}

/// The eight register and memory forms of one group-1 operation
/// (`add` `or` `and` `sub` `xor` `cmp`), whose opcodes all follow from
/// the `/digit`: `digit << 3 | 1` is `op r/m, r`, `digit << 3 | 3` is
/// `op r, r/m`.
macro_rules! group1 {
    (
        $m:literal, $up:literal, $digit:literal, $mr:literal, $rm:literal, $acc:literal,
        $rr:ident $ri:ident $rmf:ident $mrf:ident,
        $rr32:ident $ri32:ident $rm32:ident $mr32:ident
    ) => {
        #[doc = concat!("`", $m, " dst, src`, 64-bit. `REX.W + ", $mr, " /r` ", $up, " r/m64, r64.")]
        pub const fn $rr(dst: Gpr, src: Gpr) -> Insn {
            rr(op(true, &[$digit << 3 | 1]), src, dst)
        }

        #[doc = concat!("`", $m, " dst, imm`, 64-bit, `imm` sign-extended. `REX.W + 83 /", $digit, " ib` ", $up, " r/m64, imm8 when `imm` fits a byte, else `REX.W + ", $acc, " id` ", $up, " RAX, imm32 for rax and `REX.W + 81 /", $digit, " id` ", $up, " r/m64, imm32.")]
        pub const fn $ri(dst: Gpr, imm: i32) -> Insn {
            group1_i($digit, true, Rm::Reg(dst.enc()), imm)
        }

        #[doc = concat!("`", $m, " dst, qword [m]`. `REX.W + ", $rm, " /r` ", $up, " r64, r/m64.")]
        pub const fn $rmf(dst: Gpr, m: Mem) -> Insn {
            rm(op(true, &[$digit << 3 | 3]), dst, m)
        }

        #[doc = concat!("`", $m, " qword [m], src`. `REX.W + ", $mr, " /r` ", $up, " r/m64, r64.")]
        pub const fn $mrf(m: Mem, src: Gpr) -> Insn {
            rm(op(true, &[$digit << 3 | 1]), src, m)
        }

        #[doc = concat!("`", $m, " dst32, src32`. `", $mr, " /r` ", $up, " r/m32, r32.")]
        pub const fn $rr32(dst: Gpr, src: Gpr) -> Insn {
            rr(op(false, &[$digit << 3 | 1]), src, dst)
        }

        #[doc = concat!("`", $m, " dst32, imm`. `83 /", $digit, " ib` ", $up, " r/m32, imm8 when `imm` fits a sign-extended byte, else `", $acc, " id` ", $up, " EAX, imm32 for eax and `81 /", $digit, " id` ", $up, " r/m32, imm32.")]
        pub const fn $ri32(dst: Gpr, imm: i32) -> Insn {
            group1_i($digit, false, Rm::Reg(dst.enc()), imm)
        }

        #[doc = concat!("`", $m, " dst32, dword [m]`. `", $rm, " /r` ", $up, " r32, r/m32.")]
        pub const fn $rm32(dst: Gpr, m: Mem) -> Insn {
            rm(op(false, &[$digit << 3 | 3]), dst, m)
        }

        #[doc = concat!("`", $m, " dword [m], src32`. `", $mr, " /r` ", $up, " r/m32, r32.")]
        pub const fn $mr32(m: Mem, src: Gpr) -> Insn {
            rm(op(false, &[$digit << 3 | 1]), src, m)
        }
    };
}
pub(crate) use group1;

group1!("add", "ADD", 0, "01", "03", "05",
    add_rr add_ri add_rm add_mr, add32_rr add32_ri add32_rm add32_mr);
group1!("sub", "SUB", 5, "29", "2B", "2D",
    sub_rr sub_ri sub_rm sub_mr, sub32_rr sub32_ri sub32_rm sub32_mr);
group1!("cmp", "CMP", 7, "39", "3B", "3D",
    cmp_rr cmp_ri cmp_rm cmp_mr, cmp32_rr cmp32_ri cmp32_rm cmp32_mr);

/// `cmp qword [m], imm`, `imm` sign-extended. `REX.W + 83 /7 ib`
/// CMP r/m64, imm8 when `imm` fits a byte, else `REX.W + 81 /7 id`
/// CMP r/m64, imm32.
pub const fn cmp_mi(m: Mem, imm: i32) -> Insn {
    group1_i(7, true, Rm::Mem(m), imm)
}

/// `cmp dword [m], imm`. `83 /7 ib` CMP r/m32, imm8 when `imm` fits a
/// sign-extended byte, else `81 /7 id` CMP r/m32, imm32.
pub const fn cmp32_mi(m: Mem, imm: i32) -> Insn {
    group1_i(7, false, Rm::Mem(m), imm)
}

/// `add dword [m], imm`. `83 /0 ib` ADD r/m32, imm8 when `imm` fits a
/// sign-extended byte, else `81 /0 id` ADD r/m32, imm32.
pub const fn add32_mi(m: Mem, imm: i32) -> Insn {
    group1_i(0, false, Rm::Mem(m), imm)
}

/// `sub dword [m], imm`. `83 /5 ib` SUB r/m32, imm8 when `imm` fits a
/// sign-extended byte, else `81 /5 id` SUB r/m32, imm32.
pub const fn sub32_mi(m: Mem, imm: i32) -> Insn {
    group1_i(5, false, Rm::Mem(m), imm)
}

/// `test byte [m], imm`. `F6 /0 ib` TEST r/m8, imm8.
pub const fn test8_mi(m: Mem, imm: u8) -> Insn {
    let mut b = encode(op(false, &[0xF6]), 0, Rm::Mem(m));
    b.byte(imm);
    b.finish()
}

/// `test a, b`, 64-bit. `REX.W + 85 /r` TEST r/m64, r64.
pub const fn test_rr(a: Gpr, b: Gpr) -> Insn {
    rr(op(true, &[0x85]), b, a)
}

/// `test a32, b32`. `85 /r` TEST r/m32, r32.
pub const fn test32_rr(a: Gpr, b: Gpr) -> Insn {
    rr(op(false, &[0x85]), b, a)
}

/// `test` has no sign-extended imm8 form: `A9 id` for the accumulator,
/// else `F7 /0 id`.
const fn test_i(w: bool, a: Gpr, imm: i32) -> Insn {
    let mut b = if a.enc() == 0 {
        let mut b = Builder::new();
        b.rex(w, false, false, false, false);
        b.byte(0xA9);
        b
    } else {
        ext_r(op(w, &[0xF7]), 0, a)
    };
    b.imm32(imm as u32);
    b.finish()
}

/// `test a, imm`, 64-bit, `imm` sign-extended. `REX.W + A9 id`
/// TEST RAX, imm32 for rax, else `REX.W + F7 /0 id` TEST r/m64, imm32.
pub const fn test_ri(a: Gpr, imm: i32) -> Insn {
    test_i(true, a, imm)
}

/// `test a32, imm`. `A9 id` TEST EAX, imm32 for eax, else `F7 /0 id`
/// TEST r/m32, imm32.
pub const fn test32_ri(a: Gpr, imm: i32) -> Insn {
    test_i(false, a, imm)
}

/// `test qword [m], b`; `test` commutes, so this is also the
/// register-memory form. `REX.W + 85 /r` TEST r/m64, r64.
pub const fn test_mr(m: Mem, b: Gpr) -> Insn {
    rm(op(true, &[0x85]), b, m)
}

/// `test dword [m], b32`. `85 /r` TEST r/m32, r32.
pub const fn test32_mr(m: Mem, b: Gpr) -> Insn {
    rm(op(false, &[0x85]), b, m)
}

/// `imul dst, src`, 64-bit, the low half of the product.
/// `REX.W + 0F AF /r` IMUL r64, r/m64.
pub const fn imul_rr(dst: Gpr, src: Gpr) -> Insn {
    rr(op(true, &[0x0F, 0xAF]), dst, src)
}

/// `imul dst32, src32`. `0F AF /r` IMUL r32, r/m32.
pub const fn imul32_rr(dst: Gpr, src: Gpr) -> Insn {
    rr(op(false, &[0x0F, 0xAF]), dst, src)
}

const fn imul_i(w: bool, dst: Gpr, src: Gpr, imm: i32) -> Insn {
    let short = imm == imm as i8 as i32;
    let opcode = if short { 0x6B } else { 0x69 };
    let mut b = encode(op(w, &[opcode]), dst.enc(), Rm::Reg(src.enc()));
    if short {
        b.byte(imm as u8);
    } else {
        b.imm32(imm as u32);
    }
    b.finish()
}

/// `imul dst, src, imm`, 64-bit, `imm` sign-extended.
/// `REX.W + 6B /r ib` IMUL r64, r/m64, imm8 when `imm` fits a byte,
/// else `REX.W + 69 /r id` IMUL r64, r/m64, imm32.
pub const fn imul_rri(dst: Gpr, src: Gpr, imm: i32) -> Insn {
    imul_i(true, dst, src, imm)
}

/// `imul dst32, src32, imm`. `6B /r ib` IMUL r32, r/m32, imm8 when
/// `imm` fits a sign-extended byte, else `69 /r id` IMUL r32, r/m32,
/// imm32.
pub const fn imul32_rri(dst: Gpr, src: Gpr, imm: i32) -> Insn {
    imul_i(false, dst, src, imm)
}

/// `neg dst`, 64-bit. `REX.W + F7 /3` NEG r/m64.
pub const fn neg_r(dst: Gpr) -> Insn {
    ext_r(op(true, &[0xF7]), 3, dst).finish()
}

/// `neg dst32`. `F7 /3` NEG r/m32.
pub const fn neg32_r(dst: Gpr) -> Insn {
    ext_r(op(false, &[0xF7]), 3, dst).finish()
}

/// `cqo`: rdx becomes the sign of rax, ahead of a 64-bit `idiv`.
/// `REX.W + 99` CQO.
pub const fn cqo() -> Insn {
    let mut b = Builder::new();
    b.bytes(&[0x48, 0x99]);
    b.finish()
}

/// `cdq`: edx becomes the sign of eax, ahead of a 32-bit `idiv`.
/// `99` CDQ.
pub const fn cdq() -> Insn {
    let mut b = Builder::new();
    b.byte(0x99);
    b.finish()
}

/// `idiv src`, 64-bit: rdx:rax divided by `src`, signed; quotient in
/// rax, remainder in rdx. `REX.W + F7 /7` IDIV r/m64.
pub const fn idiv_r(src: Gpr) -> Insn {
    ext_r(op(true, &[0xF7]), 7, src).finish()
}

/// `idiv src32`: edx:eax divided by `src`, signed. `F7 /7` IDIV r/m32.
pub const fn idiv32_r(src: Gpr) -> Insn {
    ext_r(op(false, &[0xF7]), 7, src).finish()
}

/// `div src`, 64-bit: rdx:rax divided by `src`, unsigned; quotient in
/// rax, remainder in rdx. `REX.W + F7 /6` DIV r/m64.
pub const fn div_r(src: Gpr) -> Insn {
    ext_r(op(true, &[0xF7]), 6, src).finish()
}

/// `div src32`: edx:eax divided by `src`, unsigned. `F7 /6` DIV r/m32.
pub const fn div32_r(src: Gpr) -> Insn {
    ext_r(op(false, &[0xF7]), 6, src).finish()
}

#[cfg(test)]
mod tests;
