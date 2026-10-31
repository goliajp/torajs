//! Memory operands and the ModRM / SIB / displacement bytes that encode
//! them.
//!
//! The irregular corners of the addressing forms (Intel SDM Vol. 2A,
//! Tables 2-2 and 2-3) are handled here and nowhere else:
//!
//! - rsp and r12 as a base always need a SIB byte (`rm = 100` means
//!   "SIB follows");
//! - rbp and r13 as a base never use `mod = 00` (`mod = 00, rm = 101`
//!   means rip-relative, and `base = 101` in a SIB with `mod = 00`
//!   means "no base"), so a zero displacement goes out as `disp8 = 0`;
//! - a displacement in `-128..=127` takes one byte, any other four.

use crate::insn::{Builder, Insn};
use crate::reg::{Gpr, Index, Scale};

/// The base of a memory operand.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Base {
    /// A general-purpose register.
    Gpr(Gpr),
    /// The address of the next instruction.
    Rip,
}

/// A memory operand: `[base + disp]`, `[base + index * scale + disp]` or
/// a rip-relative operand whose field is pre-filled as an
/// `R_X86_64_PC32` addend, so the relocated operand addresses `S + disp`
/// (unrelocated, the field means nothing).
///
/// A rip-relative operand cannot carry an index: no constructor builds
/// one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Mem {
    base: Base,
    index: Option<(Index, Scale)>,
    disp: i32,
}

impl Mem {
    /// `[g]`
    pub const fn base(g: Gpr) -> Mem {
        Mem::base_disp(g, 0)
    }

    /// `[g + disp]`
    pub const fn base_disp(g: Gpr, disp: i32) -> Mem {
        Mem {
            base: Base::Gpr(g),
            index: None,
            disp,
        }
    }

    /// `[g + i * s + disp]`
    pub const fn base_index(g: Gpr, i: Index, s: Scale, disp: i32) -> Mem {
        Mem {
            base: Base::Gpr(g),
            index: Some((i, s)),
            disp,
        }
    }

    /// `[rip + disp]`. The encoded field is relative to the end of the
    /// instruction and is pre-filled for an `R_X86_64_PC32` relocation
    /// (see [`Insn::rel32_at`](crate::Insn::rel32_at)): once relocated
    /// against a symbol `S`, the operand addresses `S + disp`.
    pub const fn rip(disp: i32) -> Mem {
        Mem {
            base: Base::Rip,
            index: None,
            disp,
        }
    }
}

/// The r/m operand of a ModRM-encoded instruction.
#[derive(Clone, Copy)]
pub(crate) enum Rm {
    /// A register, by its 4-bit encoding (`mod = 11`).
    Reg(u8),
    Mem(Mem),
}

/// The fixed part of a ModRM-encoded instruction.
#[derive(Clone, Copy)]
pub(crate) struct Op<'a> {
    /// A mandatory or operand-size prefix (`0x66`, `0xF2`, `0xF3`), or 0.
    pub(crate) prefix: u8,
    /// REX.W: 64-bit operand size.
    pub(crate) w: bool,
    /// An 8-bit register operand in spl / bpl / sil / dil.
    pub(crate) byte_rex: bool,
    pub(crate) opcode: &'a [u8],
}

/// `prefix REX opcode ModRM [SIB] [disp]`, with the ModRM reg field
/// `reg` (a 4-bit register encoding or an opcode extension `/digit`).
/// The caller appends any immediate and finishes the instruction.
pub(crate) const fn encode(op: Op<'_>, reg: u8, rm: Rm) -> Builder {
    let mut b = Builder::new();
    if op.prefix != 0 {
        b.byte(op.prefix);
    }
    let r = reg >= 8;
    let reg3 = (reg & 7) << 3;
    match rm {
        Rm::Reg(g) => {
            b.rex(op.w, r, false, g >= 8, op.byte_rex);
            b.bytes(op.opcode);
            b.byte(0xC0 | reg3 | (g & 7));
        }
        Rm::Mem(Mem {
            base: Base::Rip,
            disp,
            ..
        }) => {
            b.rex(op.w, r, false, false, op.byte_rex);
            b.bytes(op.opcode);
            b.byte(reg3 | 0b101);
            b.rel32(disp);
        }
        Rm::Mem(Mem {
            base: Base::Gpr(base),
            index,
            disp,
        }) => {
            let (x, sib) = match index {
                Some((i, s)) => {
                    let i = i.gpr();
                    (i.ext(), Some((s as u8) << 6 | i.low3() << 3 | base.low3()))
                }
                // index 100 is "no index"
                None if base.low3() == 0b100 => (false, Some(0b00_100_100)),
                None => (false, None),
            };
            let md = if disp == 0 && base.low3() != 0b101 {
                0b00
            } else if disp == disp as i8 as i32 {
                0b01
            } else {
                0b10
            };
            let rm3 = if sib.is_some() { 0b100 } else { base.low3() };
            b.rex(op.w, r, x, base.ext(), op.byte_rex);
            b.bytes(op.opcode);
            b.byte(md << 6 | reg3 | rm3);
            if let Some(sib) = sib {
                b.byte(sib);
            }
            match md {
                0b01 => b.byte(disp as u8),
                0b10 => b.imm32(disp as u32),
                _ => {}
            }
        }
    }
    b
}

/// An [`Op`] with no prefix and no byte-register REX.
pub(crate) const fn op(w: bool, opcode: &[u8]) -> Op<'_> {
    Op {
        prefix: 0,
        w,
        byte_rex: false,
        opcode,
    }
}

/// `opcode reg, r/m` with a register r/m.
pub(crate) const fn rr(op: Op<'_>, reg: Gpr, rm: Gpr) -> Insn {
    encode(op, reg.enc(), Rm::Reg(rm.enc())).finish()
}

/// `opcode reg, r/m` with a memory r/m.
pub(crate) const fn rm(op: Op<'_>, reg: Gpr, m: Mem) -> Insn {
    encode(op, reg.enc(), Rm::Mem(m)).finish()
}

/// `opcode /digit` with a register r/m, no immediate.
pub(crate) const fn ext_r(op: Op<'_>, digit: u8, g: Gpr) -> Builder {
    encode(op, digit, Rm::Reg(g.enc()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reg::Gpr::*;

    /// `REX.W + 8B /r`, MOV r64, r/m64.
    fn load(dst: Gpr, m: Mem) -> crate::Insn {
        let op = Op {
            prefix: 0,
            w: true,
            byte_rex: false,
            opcode: &[0x8B],
        };
        encode(op, dst.enc(), Rm::Mem(m)).finish()
    }

    fn ix(g: Gpr) -> Index {
        Index::new(g).unwrap()
    }

    #[test]
    fn plain_and_extended_bases() {
        assert_eq!(load(Rcx, Mem::base(Rax)).as_bytes(), [0x48, 0x8B, 0x08]);
        assert_eq!(load(Rcx, Mem::base(R8)).as_bytes(), [0x49, 0x8B, 0x08]);
        assert_eq!(load(R9, Mem::base(Rdx)).as_bytes(), [0x4C, 0x8B, 0x0A]);
    }

    #[test]
    fn rsp_and_r12_bases_take_a_sib() {
        assert_eq!(
            load(Rax, Mem::base(Rsp)).as_bytes(),
            [0x48, 0x8B, 0x04, 0x24]
        );
        assert_eq!(
            load(Rax, Mem::base(R12)).as_bytes(),
            [0x49, 0x8B, 0x04, 0x24]
        );
        assert_eq!(
            load(Rax, Mem::base_disp(Rsp, 8)).as_bytes(),
            [0x48, 0x8B, 0x44, 0x24, 0x08]
        );
    }

    #[test]
    fn rbp_and_r13_bases_force_disp8_zero() {
        assert_eq!(
            load(Rax, Mem::base(Rbp)).as_bytes(),
            [0x48, 0x8B, 0x45, 0x00]
        );
        assert_eq!(
            load(Rax, Mem::base(R13)).as_bytes(),
            [0x49, 0x8B, 0x45, 0x00]
        );
    }

    #[test]
    fn disp8_disp32_switch() {
        let at = |d| load(Rax, Mem::base_disp(Rbx, d));
        assert_eq!(at(0).as_bytes(), [0x48, 0x8B, 0x03]);
        assert_eq!(at(127).as_bytes(), [0x48, 0x8B, 0x43, 0x7F]);
        assert_eq!(at(-128).as_bytes(), [0x48, 0x8B, 0x43, 0x80]);
        assert_eq!(
            at(128).as_bytes(),
            [0x48, 0x8B, 0x83, 0x80, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            at(-129).as_bytes(),
            [0x48, 0x8B, 0x83, 0x7F, 0xFF, 0xFF, 0xFF]
        );
        for i in [at(0), at(127), at(-129)] {
            assert_eq!(i.rel32_at(), None);
        }
    }

    #[test]
    fn rip_relative_prefills_the_pc32_addend() {
        let i = load(Rax, Mem::rip(0));
        assert_eq!(i.as_bytes(), [0x48, 0x8B, 0x05, 0xFC, 0xFF, 0xFF, 0xFF]);
        assert_eq!((i.rel32_at(), i.rel32_addend()), (Some(3), Some(-4)));
        let i = load(R15, Mem::rip(0x10));
        assert_eq!(i.as_bytes(), [0x4C, 0x8B, 0x3D, 0x0C, 0x00, 0x00, 0x00]);
        assert_eq!(i.rel32_addend(), Some(0x0C));
    }

    #[test]
    fn sib_forms() {
        let rbx_rcx8 = Mem::base_index(Rbx, ix(Rcx), Scale::X8, 16);
        assert_eq!(
            load(Rax, rbx_rcx8).as_bytes(),
            [0x48, 0x8B, 0x44, 0xCB, 0x10]
        );
        // base r13 with mod 00 would mean "no base": disp8 = 0 instead
        let r13_r9 = Mem::base_index(R13, ix(R9), Scale::X1, 0);
        assert_eq!(load(Rax, r13_r9).as_bytes(), [0x4B, 0x8B, 0x44, 0x0D, 0x00]);
        let rbp_rax = Mem::base_index(Rbp, ix(Rax), Scale::X2, 0);
        assert_eq!(
            load(Rdx, rbp_rax).as_bytes(),
            [0x48, 0x8B, 0x54, 0x45, 0x00]
        );
        // rsp as base and r12 as index are both fine inside a SIB
        let rsp_r12 = Mem::base_index(Rsp, ix(R12), Scale::X4, -129);
        assert_eq!(
            load(Rax, rsp_r12).as_bytes(),
            [0x4A, 0x8B, 0x84, 0xA4, 0x7F, 0xFF, 0xFF, 0xFF]
        );
        let rax_rdx = Mem::base_index(Rax, ix(Rdx), Scale::X1, 0);
        assert_eq!(load(Rcx, rax_rdx).as_bytes(), [0x48, 0x8B, 0x0C, 0x10]);
    }

    #[test]
    fn register_operand_sets_mod_11() {
        let op = Op {
            prefix: 0,
            w: true,
            byte_rex: false,
            opcode: &[0x8B],
        };
        let i = encode(op, R10.enc(), Rm::Reg(Rbx.enc())).finish();
        assert_eq!(i.as_bytes(), [0x4C, 0x8B, 0xD3]);
    }
}
