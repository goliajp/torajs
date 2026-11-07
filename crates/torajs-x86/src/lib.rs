//! x86-64 instruction encoder.
//!
//! One `const fn` per instruction form, each returning an [`Insn`]: the
//! encoded bytes (at most 15) as a plain value, plus where its
//! rip-relative field sits. Operand width is in the function name
//! (`mov_rr` is 64-bit, `mov32_rr` 32-bit), registers and memory
//! operands are typed so that the forms the hardware cannot encode
//! cannot be written ([`Index::new`] refuses rsp, a [`Mem::rip`] operand
//! has no index), and REX, ModRM, SIB and the rsp / r12 / rbp / r13 /
//! rip special cases are handled inside. Opcodes are cited from the
//! Intel 64 and IA-32 Architectures Software Developer's Manual,
//! Volume 2.
//!
//! Names read `<mnemonic>[<width>]_<operands>`: the operand letters
//! are `r` (general-purpose register), `x` (SSE register, an [`Xmm`]),
//! `m` (memory, a [`Mem`]) and `i` (immediate), in Intel operand
//! order, and an absent width means 64-bit. A digit after the mnemonic
//! is the operand width, except in `movzx8_rr`, `movzx8_rm` and
//! `movzx16_rm`, where it is the width of the source (the destination
//! is always 32-bit, zero-extended to 64), and in the integer / double
//! conversions (`cvttsd2si32_rx`, `cvtsi2sd32_xr`), where it is the
//! width of the integer operand, source or destination; a digit after
//! the operand letters, as in `mov_ri32` and `mov_mi32`, is the
//! immediate's width.
//! `rel32` names a pc-relative target field, `rel8` a one-byte
//! displacement from the end of the instruction, and `cc` in a name
//! takes a [`Cond`] as the first argument.
//! A 32-bit form that writes a register zeroes its upper half, as the
//! hardware does.
//!
//! The encoders, by family:
//!
//! - moves: `mov_rr` `mov32_rr` `mov32_ri` `mov_ri32` `movabs`
//!   `mov_rm` `mov_mr` `mov32_rm` `mov32_mr` `mov_mi32` `mov32_mi`
//!   `mov16_mr` `mov8_mr` `movzx8_rr` `movzx8_rm` `movzx16_rm`
//!   `movsxd_rr` `movsxd_rm` `lea_rm` `xchg_rr`
//! - arithmetic, each `_rr` `_ri` `_rm` `_mr` in 64 and 32 bits:
//!   `add` `sub` `cmp`; also `cmp_mi` `cmp32_mi` `add32_mi`
//!   `sub32_mi`, `test_rr` `test_ri` `test_mr` (and 32-bit) and
//!   `test8_mi`, `imul_rr` `imul_rri` (and 32-bit),
//!   `neg_r` `neg32_r`, `cqo` `cdq`, `idiv_r` `idiv32_r` `div_r`
//!   `div32_r`
//! - logic: `and` `or` `xor` like `add`; `not_r`; `shl` `shr` `sar`
//!   as `_ri` and `_rcl`; `bsf_rr` `bsr_rr` `popcnt_rr`; `bt_ri`;
//!   `cmovcc_rr` `cmovcc_rm`; each also in 32 bits; and `setcc8_r`
//! - control flow: `jmp_rel8` `jcc_rel8` `jmp_rel32` `jcc_rel32`
//!   `call_rel32` `jmp_r` `call_r` `ret` `ret_imm16` `push_r` `pop_r`
//!   `nop` (1 to 9 bytes) `ud2` `int3` `syscall`
//! - scalar double: `movsd_xm` `movsd_mx` `movsd_xx` `movapd_xx`
//!   `movq_xr` `movq_rx`; `addsd` `subsd` `mulsd` `divsd` `sqrtsd`
//!   `ucomisd` `andpd` `andnpd` `orpd` `xorpd`, each `_xx` and `_xm`;
//!   `cvttsd2si_rx` `cvttsd2si32_rx` `cvtsi2sd_xr` `cvtsi2sd32_xr`;
//!   `roundsd_xxi` with a [`Round`] mode
//! - 128-bit SIMD: `movdqu_xm` `movdqu_mx` `movdqa_xm` `movdqa_mx`
//!   `movaps_xm` `movaps_mx` `pinsrq_xri` `pextrq_rxi`; `paddq` `psubq`
//!   `pand` `pandn` `por` `pxor` `pcmpeqq` `pcmpgtq` `pblendvb` `addpd`
//!   `subpd` `mulpd` `divpd` `ptest` `punpcklqdq`, each `_xx` and `_xm`;
//!   `cmppd_xxi` with an [`FpCmp`] predicate, `roundpd_xxi`,
//!   `palignr_xxi`, `pshufd_xxi`
//!
//! A rip-relative field comes pre-filled with the addend of an
//! `R_X86_64_PC32` relocation, the convention of LLVM and the GNU
//! assembler, so a caller records `(offset + rel32_at, rel32_addend)`
//! as the relocation, or resolves it in place with [`patch_rel32`].
//!
//! `no_std` without `alloc`, no dependencies, no `unsafe`.
//!
//! ```
//! use torajs_x86::{Gpr, Mem, lea_rm, mov_rm};
//!
//! let load = mov_rm(Gpr::Rax, Mem::base_disp(Gpr::Rsp, 8));
//! assert_eq!(load.as_bytes(), [0x48, 0x8B, 0x44, 0x24, 0x08]);
//!
//! let addr = lea_rm(Gpr::Rdi, Mem::rip(0));
//! assert_eq!(addr.as_bytes(), [0x48, 0x8D, 0x3D, 0xFC, 0xFF, 0xFF, 0xFF]);
//! assert_eq!((addr.rel32_at(), addr.rel32_addend()), (Some(3), Some(-4)));
//! ```

#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs, missing_debug_implementations)]

mod ctrl;
mod insn;
mod int_arith;
mod int_logic;
mod int_mov;
mod mem;
mod reg;
mod simd;
mod sse;

pub use ctrl::{
    call_r, call_rel32, int3, jcc_rel8, jcc_rel32, jmp_r, jmp_rel8, jmp_rel32, nop, pop_r, push_r,
    ret, ret_imm16, syscall, ud2,
};
pub use insn::{Insn, patch_rel32};
pub use int_arith::{
    add_mr, add_ri, add_rm, add_rr, add32_mi, add32_mr, add32_ri, add32_rm, add32_rr, cdq, cmp_mi,
    cmp_mr, cmp_ri, cmp_rm, cmp_rr, cmp32_mi, cmp32_mr, cmp32_ri, cmp32_rm, cmp32_rr, cqo, div_r,
    div32_r, idiv_r, idiv32_r, imul_rr, imul_rri, imul32_rr, imul32_rri, neg_r, neg32_r, sub_mr,
    sub_ri, sub_rm, sub_rr, sub32_mi, sub32_mr, sub32_ri, sub32_rm, sub32_rr, test_mr, test_ri,
    test_rr, test8_mi, test32_mr, test32_ri, test32_rr,
};
pub use int_logic::{
    and_mr, and_ri, and_rm, and_rr, and32_mr, and32_ri, and32_rm, and32_rr, bsf_rr, bsf32_rr,
    bsr_rr, bsr32_rr, bt_ri, bt32_ri, cmovcc_rm, cmovcc_rr, cmovcc32_rm, cmovcc32_rr, not_r,
    not32_r, or_mr, or_ri, or_rm, or_rr, or32_mr, or32_ri, or32_rm, or32_rr, popcnt_rr,
    popcnt32_rr, sar_rcl, sar_ri, sar32_rcl, sar32_ri, setcc8_r, shl_rcl, shl_ri, shl32_rcl,
    shl32_ri, shr_rcl, shr_ri, shr32_rcl, shr32_ri, xor_mr, xor_ri, xor_rm, xor_rr, xor32_mr,
    xor32_ri, xor32_rm, xor32_rr,
};
pub use int_mov::{
    lea_rm, mov_mi32, mov_mr, mov_ri32, mov_rm, mov_rr, mov8_mr, mov16_mr, mov32_mi, mov32_mr,
    mov32_ri, mov32_rm, mov32_rr, movabs, movsxd_rm, movsxd_rr, movzx8_rm, movzx8_rr, movzx16_rm,
    xchg_rr,
};
pub use mem::Mem;
pub use reg::{Cond, Gpr, Index, Scale, Xmm};
pub use simd::{
    FpCmp, addpd_xm, addpd_xx, cmppd_xxi, divpd_xm, divpd_xx, movaps_mx, movaps_xm, movdqa_mx,
    movdqa_xm, movdqu_mx, movdqu_xm, mulpd_xm, mulpd_xx, paddq_xm, paddq_xx, palignr_xxi, pand_xm,
    pand_xx, pandn_xm, pandn_xx, pblendvb_xm, pblendvb_xx, pcmpeqq_xm, pcmpeqq_xx, pcmpgtq_xm,
    pcmpgtq_xx, pextrq_rxi, pinsrq_xri, por_xm, por_xx, pshufd_xxi, psubq_xm, psubq_xx, ptest_xm,
    ptest_xx, punpcklqdq_xm, punpcklqdq_xx, pxor_xm, pxor_xx, roundpd_xxi, subpd_xm, subpd_xx,
};
pub use sse::{
    Round, addsd_xm, addsd_xx, andnpd_xm, andnpd_xx, andpd_xm, andpd_xx, cvtsi2sd_xr,
    cvtsi2sd32_xr, cvttsd2si_rx, cvttsd2si32_rx, divsd_xm, divsd_xx, movapd_xx, movq_rx, movq_xr,
    movsd_mx, movsd_xm, movsd_xx, mulsd_xm, mulsd_xx, orpd_xm, orpd_xx, roundsd_xxi, sqrtsd_xm,
    sqrtsd_xx, subsd_xm, subsd_xx, ucomisd_xm, ucomisd_xx, xorpd_xm, xorpd_xx,
};
