//! 128-bit SIMD on two 64-bit lanes: unaligned and aligned vector
//! moves, lane insert / extract, integer and double-precision lane
//! arithmetic, lane comparisons, blends, shuffles and `ptest`.
//!
//! As in the scalar family, an `xmm, xmm/m128` instruction comes as
//! `_xx` and `_xm`; its memory operand faults unless 16-byte aligned
//! (`movdqu` is the unaligned load and store). The newest instructions
//! here are SSE4.2 (`pcmpgtq`), all within x86-64-v2.

use crate::insn::Insn;
use crate::mem::Mem;
use crate::reg::{Gpr, Xmm};
use crate::sse::{Round, mem, regs, sse_rm, xop, xxi};

/// The predicate of `cmppd`, its imm8 (Intel SDM Vol. 2A, CMPPD,
/// Table 3-1). Each lane becomes all ones where the predicate holds.
/// The ordered predicates are false for a NaN lane, the negated ones
/// true; `a > b` is `Lt` with the operands swapped.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum FpCmp {
    /// `==`, ordered (`imm8 = 0`)
    Eq = 0,
    /// `<`, ordered (`1`)
    Lt,
    /// `<=`, ordered (`2`)
    Le,
    /// either lane is NaN (`3`)
    Unord,
    /// `!=`, or either is NaN (`4`)
    Neq,
    /// `!(a < b)` (`5`)
    Nlt,
    /// `!(a <= b)` (`6`)
    Nle,
    /// neither lane is NaN (`7`)
    Ord,
}

/// `movdqu dst, xmmword [m]`, any alignment. `F3 0F 6F /r`
/// MOVDQU xmm1, xmm2/m128.
pub const fn movdqu_xm(dst: Xmm, m: Mem) -> Insn {
    mem(xop(0xF3, false, &[0x0F, 0x6F]), dst.enc(), m).finish()
}

/// `movdqu xmmword [m], src`, any alignment. `F3 0F 7F /r`
/// MOVDQU xmm2/m128, xmm1.
pub const fn movdqu_mx(m: Mem, src: Xmm) -> Insn {
    mem(xop(0xF3, false, &[0x0F, 0x7F]), src.enc(), m).finish()
}

/// `movdqa dst, xmmword [m]`; `m` must be 16-byte aligned.
/// `66 0F 6F /r` MOVDQA xmm1, xmm2/m128.
pub const fn movdqa_xm(dst: Xmm, m: Mem) -> Insn {
    mem(xop(0x66, false, &[0x0F, 0x6F]), dst.enc(), m).finish()
}

/// `movdqa xmmword [m], src`; `m` must be 16-byte aligned.
/// `66 0F 7F /r` MOVDQA xmm2/m128, xmm1.
pub const fn movdqa_mx(m: Mem, src: Xmm) -> Insn {
    mem(xop(0x66, false, &[0x0F, 0x7F]), src.enc(), m).finish()
}

/// `movaps dst, xmmword [m]`, all 128 bits; `m` must be 16-byte
/// aligned. One byte shorter than [`movdqa_xm`], in the floating-point
/// domain. `0F 28 /r` MOVAPS xmm1, xmm2/m128.
pub const fn movaps_xm(dst: Xmm, m: Mem) -> Insn {
    mem(xop(0, false, &[0x0F, 0x28]), dst.enc(), m).finish()
}

/// `movaps xmmword [m], src`; `m` must be 16-byte aligned.
/// `0F 29 /r` MOVAPS xmm2/m128, xmm1.
pub const fn movaps_mx(m: Mem, src: Xmm) -> Insn {
    mem(xop(0, false, &[0x0F, 0x29]), src.enc(), m).finish()
}

/// `pinsrq dst, src, lane`, `lane < 2`: `src` into that 64-bit lane of
/// `dst`, the other kept. Needs SSE4.1 (x86-64-v2).
/// `66 REX.W 0F 3A 22 /r ib` PINSRQ xmm1, r/m64, imm8.
pub const fn pinsrq_xri(dst: Xmm, src: Gpr, lane: u8) -> Insn {
    debug_assert!(lane < 2, "lane out of range");
    let mut b = regs(xop(0x66, true, &[0x0F, 0x3A, 0x22]), dst.enc(), src.enc());
    b.byte(lane);
    b.finish()
}

/// `pextrq dst, src, lane`, `lane < 2`: that 64-bit lane of `src`.
/// Needs SSE4.1 (x86-64-v2). `66 REX.W 0F 3A 16 /r ib`
/// PEXTRQ r/m64, xmm2, imm8.
pub const fn pextrq_rxi(dst: Gpr, src: Xmm, lane: u8) -> Insn {
    debug_assert!(lane < 2, "lane out of range");
    let mut b = regs(xop(0x66, true, &[0x0F, 0x3A, 0x16]), src.enc(), dst.enc());
    b.byte(lane);
    b.finish()
}

sse_rm!(paddq_xx paddq_xm, "paddq", "xmmword", 0x66, [0x0F, 0xD4],
    "66 0F D4 /r", "PADDQ xmm1, xmm2/m128", " Wrapping, per 64-bit lane.", " `m` must be 16-byte aligned.");
sse_rm!(psubq_xx psubq_xm, "psubq", "xmmword", 0x66, [0x0F, 0xFB],
    "66 0F FB /r", "PSUBQ xmm1, xmm2/m128", " Wrapping, per 64-bit lane.", " `m` must be 16-byte aligned.");
sse_rm!(pand_xx pand_xm, "pand", "xmmword", 0x66, [0x0F, 0xDB],
    "66 0F DB /r", "PAND xmm1, xmm2/m128", "", " `m` must be 16-byte aligned.");
sse_rm!(pandn_xx pandn_xm, "pandn", "xmmword", 0x66, [0x0F, 0xDF],
    "66 0F DF /r", "PANDN xmm1, xmm2/m128", " `dst` becomes `!dst & src`.", " `m` must be 16-byte aligned.");
sse_rm!(por_xx por_xm, "por", "xmmword", 0x66, [0x0F, 0xEB],
    "66 0F EB /r", "POR xmm1, xmm2/m128", "", " `m` must be 16-byte aligned.");
sse_rm!(pxor_xx pxor_xm, "pxor", "xmmword", 0x66, [0x0F, 0xEF],
    "66 0F EF /r", "PXOR xmm1, xmm2/m128",
    " `pxor x, x` is the dependency-breaking zero idiom.", " `m` must be 16-byte aligned.");
sse_rm!(pcmpeqq_xx pcmpeqq_xm, "pcmpeqq", "xmmword", 0x66, [0x0F, 0x38, 0x29],
    "66 0F 38 29 /r", "PCMPEQQ xmm1, xmm2/m128",
    " Each 64-bit lane becomes all ones where equal, else zero; `pcmpeqq x, x` sets every bit. \
    Needs SSE4.1 (x86-64-v2).",
    " `m` must be 16-byte aligned.");
sse_rm!(pcmpgtq_xx pcmpgtq_xm, "pcmpgtq", "xmmword", 0x66, [0x0F, 0x38, 0x37],
    "66 0F 38 37 /r", "PCMPGTQ xmm1, xmm2/m128",
    " Each 64-bit lane becomes all ones where `dst > src`, signed, else zero. \
    Needs SSE4.2 (x86-64-v2).",
    " `m` must be 16-byte aligned.");
sse_rm!(pblendvb_xx pblendvb_xm, "pblendvb", "xmmword", 0x66, [0x0F, 0x38, 0x10],
    "66 0F 38 10 /r", "PBLENDVB xmm1, xmm2/m128, &lt;XMM0&gt;",
    " Each byte of `dst` is replaced by the byte of the source where the top bit of the \
    same byte of xmm0, the implicit mask, is set. Needs SSE4.1 (x86-64-v2).",
    " `m` must be 16-byte aligned.");
sse_rm!(addpd_xx addpd_xm, "addpd", "xmmword", 0x66, [0x0F, 0x58],
    "66 0F 58 /r", "ADDPD xmm1, xmm2/m128", "", " `m` must be 16-byte aligned.");
sse_rm!(subpd_xx subpd_xm, "subpd", "xmmword", 0x66, [0x0F, 0x5C],
    "66 0F 5C /r", "SUBPD xmm1, xmm2/m128", "", " `m` must be 16-byte aligned.");
sse_rm!(mulpd_xx mulpd_xm, "mulpd", "xmmword", 0x66, [0x0F, 0x59],
    "66 0F 59 /r", "MULPD xmm1, xmm2/m128", "", " `m` must be 16-byte aligned.");
sse_rm!(divpd_xx divpd_xm, "divpd", "xmmword", 0x66, [0x0F, 0x5E],
    "66 0F 5E /r", "DIVPD xmm1, xmm2/m128", "", " `m` must be 16-byte aligned.");
sse_rm!(ptest_xx ptest_xm, "ptest", "xmmword", 0x66, [0x0F, 0x38, 0x17],
    "66 0F 38 17 /r", "PTEST xmm1, xmm2/m128",
    " Writes no register: ZF is set when `dst & src` is zero, CF when `!dst & src` is zero. \
    Needs SSE4.1 (x86-64-v2).",
    " `m` must be 16-byte aligned.");
sse_rm!(punpcklqdq_xx punpcklqdq_xm, "punpcklqdq", "xmmword", 0x66, [0x0F, 0x6C],
    "66 0F 6C /r", "PUNPCKLQDQ xmm1, xmm2/m128",
    " The low lane of `dst` stays, the low lane of the source becomes the high lane; \
    `punpcklqdq x, x` copies the low lane into both.",
    " `m` must be 16-byte aligned.");

/// `cmppd dst, src, p`: each lane of `dst` becomes all ones where
/// `dst p src` holds, else zero. `66 0F C2 /r ib`
/// CMPPD xmm1, xmm2/m128, imm8.
pub const fn cmppd_xxi(dst: Xmm, src: Xmm, p: FpCmp) -> Insn {
    xxi(xop(0x66, false, &[0x0F, 0xC2]), dst, src, p as u8)
}

/// `roundpd dst, src, mode`: both lanes rounded to integral values.
/// Needs SSE4.1 (x86-64-v2). `66 0F 3A 09 /r ib`
/// ROUNDPD xmm1, xmm2/m128, imm8.
pub const fn roundpd_xxi(dst: Xmm, src: Xmm, mode: Round) -> Insn {
    xxi(xop(0x66, false, &[0x0F, 0x3A, 0x09]), dst, src, mode as u8)
}

/// `palignr dst, src, n`, `n < 32`: the 32 bytes `dst:src` shifted
/// right by `n` bytes, low 16 kept; `n = 8` gives the high lane of
/// `src` and the low lane of `dst`. Needs SSSE3 (x86-64-v2).
/// `66 0F 3A 0F /r ib` PALIGNR xmm1, xmm2/m128, imm8.
pub const fn palignr_xxi(dst: Xmm, src: Xmm, n: u8) -> Insn {
    debug_assert!(n < 32, "byte shift out of range");
    xxi(xop(0x66, false, &[0x0F, 0x3A, 0x0F]), dst, src, n)
}

/// `pshufd dst, src, order`: 32-bit lane `i` of `dst` is lane
/// `order >> 2i & 3` of `src`; `0x4E` swaps the two 64-bit halves.
/// `66 0F 70 /r ib` PSHUFD xmm1, xmm2/m128, imm8.
pub const fn pshufd_xxi(dst: Xmm, src: Xmm, order: u8) -> Insn {
    xxi(xop(0x66, false, &[0x0F, 0x70]), dst, src, order)
}

#[cfg(test)]
mod tests;
