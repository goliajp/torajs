//! Control flow: jumps, calls, returns, the stack and padding.
//!
//! A `rel32` form leaves its target to the caller: the field is
//! pre-filled with `-4`, the addend of an `R_X86_64_PC32` /
//! `R_X86_64_PLT32` relocation (see [`Insn::rel32_at`]), and a target in
//! the same buffer is resolved with [`patch_rel32`](crate::patch_rel32).

use crate::insn::{Builder, Insn};
use crate::mem::{ext_r, op};
use crate::reg::{Cond, Gpr};

const fn rel32(opcode: &[u8]) -> Insn {
    let mut b = Builder::new();
    b.bytes(opcode);
    b.rel32(0);
    b.finish()
}

const fn one(byte: u8) -> Insn {
    let mut b = Builder::new();
    b.byte(byte);
    b.finish()
}

/// `jmp rel32`. `E9 cd` JMP rel32.
pub const fn jmp_rel32() -> Insn {
    rel32(&[0xE9])
}

/// `j<c> rel32`. `0F 80+cc cd` Jcc rel32.
pub const fn jcc_rel32(c: Cond) -> Insn {
    rel32(&[0x0F, 0x80 | c.code()])
}

/// `jmp rel8`, `rel` bytes from the end of the instruction. `EB cb`
/// JMP rel8.
pub const fn jmp_rel8(rel: i8) -> Insn {
    let mut b = Builder::new();
    b.bytes(&[0xEB, rel as u8]);
    b.finish()
}

/// `j<c> rel8`, `rel` bytes from the end of the instruction. `70+cc cb`
/// Jcc rel8.
pub const fn jcc_rel8(c: Cond, rel: i8) -> Insn {
    let mut b = Builder::new();
    b.bytes(&[0x70 | c.code(), rel as u8]);
    b.finish()
}

/// `call rel32`. `E8 cd` CALL rel32.
pub const fn call_rel32() -> Insn {
    rel32(&[0xE8])
}

/// `jmp target`, to the address in a register. `FF /4` JMP r/m64; the
/// operand size is 64-bit without REX.W.
pub const fn jmp_r(target: Gpr) -> Insn {
    ext_r(op(false, &[0xFF]), 4, target).finish()
}

/// `call target`, to the address in a register. `FF /2` CALL r/m64;
/// the operand size is 64-bit without REX.W.
pub const fn call_r(target: Gpr) -> Insn {
    ext_r(op(false, &[0xFF]), 2, target).finish()
}

/// `ret`. `C3` RET.
pub const fn ret() -> Insn {
    one(0xC3)
}

/// `ret n`: returns, then releases `n` more bytes of the stack, the
/// arguments a callee-pops convention leaves to the callee. `C2 iw`
/// RET imm16.
pub const fn ret_imm16(n: u16) -> Insn {
    let [lo, hi] = n.to_le_bytes();
    let mut b = Builder::new();
    b.bytes(&[0xC2, lo, hi]);
    b.finish()
}

const fn plus_r(opcode: u8, g: Gpr) -> Insn {
    let mut b = Builder::new();
    b.rex(false, false, false, g.ext(), false);
    b.byte(opcode | g.low3());
    b.finish()
}

/// `push src`, 64-bit. `50+rd` PUSH r64.
pub const fn push_r(src: Gpr) -> Insn {
    plus_r(0x50, src)
}

/// `pop dst`, 64-bit. `58+rd` POP r64.
pub const fn pop_r(dst: Gpr) -> Insn {
    plus_r(0x58, dst)
}

/// The recommended multi-byte NOP sequences (Intel SDM Vol. 2B, NOP,
/// Table 4-12), indexed by length − 1.
const NOPS: [&[u8]; 9] = [
    &[0x90],
    &[0x66, 0x90],
    &[0x0F, 0x1F, 0x00],
    &[0x0F, 0x1F, 0x40, 0x00],
    &[0x0F, 0x1F, 0x44, 0x00, 0x00],
    &[0x66, 0x0F, 0x1F, 0x44, 0x00, 0x00],
    &[0x0F, 0x1F, 0x80, 0x00, 0x00, 0x00, 0x00],
    &[0x0F, 0x1F, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    &[0x66, 0x0F, 0x1F, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
];

/// A single NOP of `len` bytes: `90` NOP for one byte, `66 90` for
/// two, else `0F 1F /0` NOP r/m32 with the memory operand padded to
/// length, as the manual recommends.
///
/// # Panics
///
/// Panics unless `len` is in `1..=9`.
pub const fn nop(len: usize) -> Insn {
    assert!(matches!(len, 1..=9), "nop length must be 1..=9");
    let mut b = Builder::new();
    b.bytes(NOPS[len - 1]);
    b.finish()
}

/// `ud2`: raises an invalid-opcode exception. `0F 0B` UD2.
pub const fn ud2() -> Insn {
    let mut b = Builder::new();
    b.bytes(&[0x0F, 0x0B]);
    b.finish()
}

/// `int3`: a breakpoint trap. `CC` INT3.
pub const fn int3() -> Insn {
    one(0xCC)
}

/// `syscall`: a fast call into the operating system, which returns to
/// the next instruction with rcx and r11 overwritten. `0F 05` SYSCALL.
pub const fn syscall() -> Insn {
    let mut b = Builder::new();
    b.bytes(&[0x0F, 0x05]);
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patch_rel32;
    use crate::reg::Gpr::*;

    #[test]
    fn rel32_forms_prefill_minus_four() {
        let i = jmp_rel32();
        assert_eq!(i.as_bytes(), [0xE9, 0xFC, 0xFF, 0xFF, 0xFF]);
        assert_eq!((i.rel32_at(), i.rel32_addend()), (Some(1), Some(-4)));
        let i = call_rel32();
        assert_eq!(i.as_bytes(), [0xE8, 0xFC, 0xFF, 0xFF, 0xFF]);
        assert_eq!(i.rel32_at(), Some(1));
        let i = jcc_rel32(Cond::E);
        assert_eq!(i.as_bytes(), [0x0F, 0x84, 0xFC, 0xFF, 0xFF, 0xFF]);
        assert_eq!((i.rel32_at(), i.rel32_addend()), (Some(2), Some(-4)));
        for c in Cond::ALL {
            assert_eq!(jcc_rel32(c).as_bytes()[1], 0x80 | c.code());
        }
    }

    #[test]
    fn rel8_forms_carry_their_displacement() {
        assert_eq!(jmp_rel8(0).as_bytes(), [0xEB, 0x00]);
        assert_eq!(jmp_rel8(127).as_bytes(), [0xEB, 0x7F]);
        assert_eq!(jmp_rel8(-128).as_bytes(), [0xEB, 0x80]);
        assert_eq!(jmp_rel8(-2).as_bytes(), [0xEB, 0xFE]);
        assert_eq!(jcc_rel8(Cond::E, 5).as_bytes(), [0x74, 0x05]);
        assert_eq!(jcc_rel8(Cond::Ne, -3).as_bytes(), [0x75, 0xFD]);
        assert_eq!(jcc_rel8(Cond::G, 0x10).as_bytes(), [0x7F, 0x10]);
        for c in Cond::ALL {
            let i = jcc_rel8(c, 1);
            assert_eq!(i.as_bytes(), [0x70 | c.code(), 0x01]);
            assert_eq!(i.rel32_at(), None);
        }
        assert_eq!(jmp_rel8(1).rel32_at(), None);
    }

    #[test]
    fn patched_jumps_land_on_their_targets() {
        // jcc at 0x10 to 0x40, jmp at 0x30 back to 0x00
        let mut code = [0u8; 0x50];
        let (j, at) = (jcc_rel32(Cond::Ne), 0x10);
        code[at..at + j.len()].copy_from_slice(j.as_bytes());
        patch_rel32(&mut code, at + 2, 0x40);
        assert_eq!(code[0x12..0x16], 0x2Ai32.to_le_bytes());
        let (j, at) = (jmp_rel32(), 0x30);
        code[at..at + j.len()].copy_from_slice(j.as_bytes());
        patch_rel32(&mut code, at + 1, 0x00);
        assert_eq!(code[0x31..0x35], (-0x35i32).to_le_bytes());
    }

    #[test]
    fn indirect_jumps_and_calls() {
        assert_eq!(jmp_r(Rax).as_bytes(), [0xFF, 0xE0]);
        assert_eq!(jmp_r(R8).as_bytes(), [0x41, 0xFF, 0xE0]);
        assert_eq!(call_r(Rcx).as_bytes(), [0xFF, 0xD1]);
        assert_eq!(call_r(R11).as_bytes(), [0x41, 0xFF, 0xD3]);
        assert_eq!(ret().as_bytes(), [0xC3]);
        assert_eq!(ret_imm16(16).as_bytes(), [0xC2, 0x10, 0x00]);
        assert_eq!(ret_imm16(0x1230).as_bytes(), [0xC2, 0x30, 0x12]);
    }

    #[test]
    fn push_pop_matrix() {
        for g in Gpr::ALL {
            for (f, base) in [(push_r as fn(Gpr) -> Insn, 0x50), (pop_r, 0x58)] {
                let opc = base | g.low3();
                if g.ext() {
                    assert_eq!(f(g).as_bytes(), [0x41, opc]);
                } else {
                    assert_eq!(f(g).as_bytes(), [opc]);
                }
            }
        }
        assert_eq!(push_r(Rbp).as_bytes(), [0x55]);
        assert_eq!(push_r(R12).as_bytes(), [0x41, 0x54]);
        assert_eq!(pop_r(Rbx).as_bytes(), [0x5B]);
        assert_eq!(pop_r(R15).as_bytes(), [0x41, 0x5F]);
    }

    #[test]
    fn nops_have_the_asked_length() {
        for len in 1..=9 {
            assert_eq!(nop(len).len(), len);
            assert_eq!(nop(len).as_bytes(), NOPS[len - 1]);
        }
        assert_eq!(nop(1).as_bytes(), [0x90]);
        assert_eq!(nop(5).as_bytes(), [0x0F, 0x1F, 0x44, 0x00, 0x00]);
        assert_eq!(
            nop(9).as_bytes(),
            [0x66, 0x0F, 0x1F, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    #[should_panic]
    fn nop_of_ten_bytes_panics() {
        let _ = nop(10);
    }

    #[test]
    fn traps() {
        assert_eq!(ud2().as_bytes(), [0x0F, 0x0B]);
        assert_eq!(int3().as_bytes(), [0xCC]);
    }

    #[test]
    fn syscall_is_two_bytes() {
        let i = syscall();
        assert_eq!(i.as_bytes(), [0x0F, 0x05]);
        assert_eq!(i.rel32_at(), None);
    }
}
