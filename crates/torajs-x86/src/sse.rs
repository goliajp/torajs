//! Scalar double-precision SSE / SSE2: moves between xmm registers,
//! memory and general-purpose registers, arithmetic, comparison,
//! conversion, rounding, and the bitwise operations used on a scalar's
//! sign and on masks.
//!
//! A scalar instruction that writes an xmm register (the arithmetic,
//! `sqrtsd`, `cvtsi2sd`, `roundsd`, `movsd_xx`) replaces only its low
//! 64 bits and keeps the upper half, so it depends on the destination's
//! previous value; `movsd_xm` and `movq_xr` zero the upper half.
//!
//! An `xmm, xmm/mN` instruction comes as `_xx` (register source) and
//! `_xm` (memory source). A legacy-SSE memory operand of 128 bits
//! faults unless it is 16-byte aligned; the scalar forms read 64 bits
//! and have no alignment requirement.

use crate::insn::{Builder, Insn};
use crate::mem::{Mem, Op, Rm, encode};
use crate::reg::{Gpr, Xmm};

/// An [`Op`] with a mandatory prefix (`0x66`, `0xF2`, `0xF3`).
pub(crate) const fn xop(prefix: u8, w: bool, opcode: &[u8]) -> Op<'_> {
    Op {
        prefix,
        w,
        byte_rex: false,
        opcode,
    }
}

/// `opcode reg, r/m` with a register r/m, by 4-bit encodings.
pub(crate) const fn regs(op: Op<'_>, reg: u8, rm: u8) -> Builder {
    encode(op, reg, Rm::Reg(rm))
}

/// `opcode reg, r/m` with a memory r/m.
pub(crate) const fn mem(op: Op<'_>, reg: u8, m: Mem) -> Builder {
    encode(op, reg, Rm::Mem(m))
}

/// `opcode reg, r/m, imm8` with xmm registers in both fields.
pub(crate) const fn xxi(op: Op<'_>, dst: Xmm, src: Xmm, imm: u8) -> Insn {
    let mut b = regs(op, dst.enc(), src.enc());
    b.byte(imm);
    b.finish()
}

/// An `xmm1, xmm2/mN` instruction as an `_xx` and an `_xm` encoder.
macro_rules! sse_rm {
    (
        $xx:ident $xm:ident, $m:literal, $size:literal, $pfx:literal, [$($opc:literal),+],
        $code:literal, $text:literal, $note:literal, $mnote:literal
    ) => {
        #[doc = concat!("`", $m, " dst, src`.", $note, " `", $code, "` ", $text, ".")]
        pub const fn $xx(dst: Xmm, src: Xmm) -> Insn {
            crate::sse::regs(crate::sse::xop($pfx, false, &[$($opc),+]), dst.enc(), src.enc())
                .finish()
        }

        #[doc = concat!("`", $m, " dst, ", $size, " [m]`.", $note, $mnote, " `", $code, "` ", $text, ".")]
        pub const fn $xm(dst: Xmm, m: Mem) -> Insn {
            crate::sse::mem(crate::sse::xop($pfx, false, &[$($opc),+]), dst.enc(), m).finish()
        }
    };
}

pub(crate) use sse_rm;

/// The rounding control of `roundsd` / `roundpd`, the instruction's
/// imm8 (Intel SDM Vol. 2B, ROUNDPD, Table 4-18). Every mode but
/// [`Round::Current`] suppresses the precision exception.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Round {
    /// to nearest, ties to even (`imm8 = 0x08`)
    Nearest = 0x08,
    /// toward negative infinity, `floor` (`0x09`)
    Floor = 0x09,
    /// toward positive infinity, `ceil` (`0x0A`)
    Ceil = 0x0A,
    /// toward zero, `trunc` (`0x0B`)
    Trunc = 0x0B,
    /// the mode in MXCSR.RC, signalling an inexact result (`0x04`)
    Current = 0x04,
    /// the mode in MXCSR.RC, quietly (`0x0C`)
    CurrentQuiet = 0x0C,
}

/// `movsd dst, qword [m]`; the upper half of `dst` is zeroed.
/// `F2 0F 10 /r` MOVSD xmm1, m64.
pub const fn movsd_xm(dst: Xmm, m: Mem) -> Insn {
    mem(xop(0xF2, false, &[0x0F, 0x10]), dst.enc(), m).finish()
}

/// `movsd qword [m], src`. `F2 0F 11 /r` MOVSD m64, xmm1.
pub const fn movsd_mx(m: Mem, src: Xmm) -> Insn {
    mem(xop(0xF2, false, &[0x0F, 0x11]), src.enc(), m).finish()
}

/// `movsd dst, src`: the low 64 bits only; the upper half of `dst` is
/// kept, so the instruction depends on `dst` ([`movapd_xx`] copies the
/// whole register without that dependency). `F2 0F 10 /r`
/// MOVSD xmm1, xmm2.
pub const fn movsd_xx(dst: Xmm, src: Xmm) -> Insn {
    regs(xop(0xF2, false, &[0x0F, 0x10]), dst.enc(), src.enc()).finish()
}

/// `movapd dst, src`: all 128 bits. `66 0F 28 /r`
/// MOVAPD xmm1, xmm2/m128.
pub const fn movapd_xx(dst: Xmm, src: Xmm) -> Insn {
    regs(xop(0x66, false, &[0x0F, 0x28]), dst.enc(), src.enc()).finish()
}

/// `movq dst, src`: the bits of a 64-bit register into the low half of
/// `dst`, the upper half zeroed. `66 REX.W 0F 6E /r` MOVQ xmm, r/m64.
pub const fn movq_xr(dst: Xmm, src: Gpr) -> Insn {
    regs(xop(0x66, true, &[0x0F, 0x6E]), dst.enc(), src.enc()).finish()
}

/// `movq dst, src`: the low 64 bits of `src`. `66 REX.W 0F 7E /r`
/// MOVQ r/m64, xmm.
pub const fn movq_rx(dst: Gpr, src: Xmm) -> Insn {
    regs(xop(0x66, true, &[0x0F, 0x7E]), src.enc(), dst.enc()).finish()
}

sse_rm!(addsd_xx addsd_xm, "addsd", "qword", 0xF2, [0x0F, 0x58],
    "F2 0F 58 /r", "ADDSD xmm1, xmm2/m64", "", "");
sse_rm!(subsd_xx subsd_xm, "subsd", "qword", 0xF2, [0x0F, 0x5C],
    "F2 0F 5C /r", "SUBSD xmm1, xmm2/m64", "", "");
sse_rm!(mulsd_xx mulsd_xm, "mulsd", "qword", 0xF2, [0x0F, 0x59],
    "F2 0F 59 /r", "MULSD xmm1, xmm2/m64", "", "");
sse_rm!(divsd_xx divsd_xm, "divsd", "qword", 0xF2, [0x0F, 0x5E],
    "F2 0F 5E /r", "DIVSD xmm1, xmm2/m64", "", "");
sse_rm!(sqrtsd_xx sqrtsd_xm, "sqrtsd", "qword", 0xF2, [0x0F, 0x51],
    "F2 0F 51 /r", "SQRTSD xmm1, xmm2/m64", " The upper half of `dst` is kept.", "");
sse_rm!(ucomisd_xx ucomisd_xm, "ucomisd", "qword", 0x66, [0x0F, 0x2E],
    "66 0F 2E /r", "UCOMISD xmm1, xmm2/m64",
    " Compares the low doubles into ZF, PF and CF, read as unsigned. Unordered sets all three, so \
    `B` is `<` or unordered, `E` is `==` or unordered, and only the `A` / `AE` side is false \
    when an operand is NaN; `P` means a NaN operand.",
    "");

const fn cvt_rx(w: bool, dst: Gpr, src: Xmm) -> Insn {
    regs(xop(0xF2, w, &[0x0F, 0x2C]), dst.enc(), src.enc()).finish()
}

const fn cvt_xr(w: bool, dst: Xmm, src: Gpr) -> Insn {
    regs(xop(0xF2, w, &[0x0F, 0x2A]), dst.enc(), src.enc()).finish()
}

/// `cvttsd2si dst, src`: the low double truncated to a signed 64-bit
/// integer; NaN and out-of-range give `i64::MIN`. `F2 REX.W 0F 2C /r`
/// CVTTSD2SI r64, xmm1/m64.
pub const fn cvttsd2si_rx(dst: Gpr, src: Xmm) -> Insn {
    cvt_rx(true, dst, src)
}

/// `cvttsd2si dst32, src`: as [`cvttsd2si_rx`] into a 32-bit register,
/// `i32::MIN` for NaN and out-of-range. `F2 0F 2C /r`
/// CVTTSD2SI r32, xmm1/m64.
pub const fn cvttsd2si32_rx(dst: Gpr, src: Xmm) -> Insn {
    cvt_rx(false, dst, src)
}

/// `cvtsi2sd dst, src`: a signed 64-bit integer to the low double of
/// `dst`, rounded by MXCSR.RC; the upper half of `dst` is kept.
/// `F2 REX.W 0F 2A /r` CVTSI2SD xmm1, r/m64.
pub const fn cvtsi2sd_xr(dst: Xmm, src: Gpr) -> Insn {
    cvt_xr(true, dst, src)
}

/// `cvtsi2sd dst, src32`: a signed 32-bit integer, converted exactly;
/// the digit is the width of the integer operand. `F2 0F 2A /r`
/// CVTSI2SD xmm1, r32/m32.
pub const fn cvtsi2sd32_xr(dst: Xmm, src: Gpr) -> Insn {
    cvt_xr(false, dst, src)
}

/// `roundsd dst, src, mode`: the low double rounded to an integral
/// value; the upper half of `dst` is kept. Needs SSE4.1 (x86-64-v2).
/// `66 0F 3A 0B /r ib` ROUNDSD xmm1, xmm2/m64, imm8.
pub const fn roundsd_xxi(dst: Xmm, src: Xmm, mode: Round) -> Insn {
    xxi(xop(0x66, false, &[0x0F, 0x3A, 0x0B]), dst, src, mode as u8)
}

sse_rm!(andpd_xx andpd_xm, "andpd", "xmmword", 0x66, [0x0F, 0x54],
    "66 0F 54 /r", "ANDPD xmm1, xmm2/m128", "", " `m` must be 16-byte aligned.");
sse_rm!(andnpd_xx andnpd_xm, "andnpd", "xmmword", 0x66, [0x0F, 0x55],
    "66 0F 55 /r", "ANDNPD xmm1, xmm2/m128", " `dst` becomes `!dst & src`.",
    " `m` must be 16-byte aligned.");
sse_rm!(orpd_xx orpd_xm, "orpd", "xmmword", 0x66, [0x0F, 0x56],
    "66 0F 56 /r", "ORPD xmm1, xmm2/m128", "", " `m` must be 16-byte aligned.");
sse_rm!(xorpd_xx xorpd_xm, "xorpd", "xmmword", 0x66, [0x0F, 0x57],
    "66 0F 57 /r", "XORPD xmm1, xmm2/m128",
    " `xorpd x, x` is the dependency-breaking zero idiom.", " `m` must be 16-byte aligned.");

#[cfg(test)]
mod tests;
