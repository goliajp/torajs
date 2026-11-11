# Changelog

All notable changes to `torajs-x86` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `Gpr` and `Xmm` register names, `Index` (a general-purpose register
  other than rsp, the only kind a SIB index can name), `Scale` and the
  condition codes `Cond`.
- `Mem`, a memory operand: `[base + disp]`, `[base + index * scale +
  disp]` or `[rip + disp]`.
- `Insn`, one encoded instruction (at most 15 bytes), with the offset
  and pre-filled addend of its rip-relative displacement, and
  `patch_rel32`.
- 64- and 32-bit moves: `mov_rr`, `mov32_rr`, `mov32_ri`, `mov_ri32`,
  `movabs`, `mov_rm`, `mov_mr`, `mov32_rm`, `mov32_mr`; `lea_rm`; and
  `xchg_rr`.
- Immediate, 16-bit and 8-bit stores and widening loads: `mov_mi32`,
  `mov32_mi`, `mov16_mr`, `mov8_mr`, `movzx8_rm`, `movzx16_rm`,
  `movsxd_rr`, `movsxd_rm`.
- Integer arithmetic: `add`, `sub` and `cmp` as `_rr`, `_ri` (the
  sign-extended imm8 and the accumulator forms picked when shorter),
  `_rm` and `_mr` in 64 and 32 bits, plus `cmp_mi` / `cmp32_mi`;
  `test_rr`, `test_ri`, `test_mr`; `imul_rr`, `imul_rri`; `neg_r`;
  `cqo`, `cdq`; `idiv_r`, `div_r`; each with a 32-bit `…32_…` form.
- Logic: `and`, `or` and `xor` in the same eight forms as `add`;
  `not_r`; `shl`, `shr` and `sar` by an immediate (`_ri`, the
  one-byte-shorter `D1` form for a count of 1) and by cl (`_rcl`);
  `bsf_rr`, `bsr_rr`, `popcnt_rr` (x86-64-v2); `bt_ri`; `cmovcc_rr`,
  `cmovcc_rm`; each with a 32-bit form; and `setcc8_r`.
- Control flow: `jmp_rel32`, `jcc_rel32` and `call_rel32` (field
  pre-filled with the `-4` addend), the short `jmp_rel8` and `jcc_rel8`
  (displacement given), `jmp_r`, `call_r`, `ret`, `ret_imm16`,
  `push_r`, `pop_r`, `nop` (the recommended 1- to 9-byte forms), `ud2`, `int3`,
  `syscall`.
- Scalar double-precision SSE: `movsd_xm`, `movsd_mx`, `movsd_xx`,
  `movapd_xx`, `movq_xr`, `movq_rx`; `addsd`, `subsd`, `mulsd`,
  `divsd`, `sqrtsd`, `ucomisd`, `andpd`, `andnpd`, `orpd` and `xorpd`,
  each as `_xx` and `_xm`; `cvttsd2si_rx`, `cvttsd2si32_rx`,
  `cvtsi2sd_xr`, `cvtsi2sd32_xr`; `roundsd_xxi` (SSE4.1) with the
  rounding control `Round`.
- 128-bit SIMD: `movdqu_xm`, `movdqu_mx`, `movdqa_xm`, `movdqa_mx`,
  `movaps_xm`, `movaps_mx`;
  `pinsrq_xri`, `pextrq_rxi`; `paddq`, `psubq`, `pand`, `pandn`, `por`,
  `pxor`, `pcmpeqq`, `pcmpgtq`, `pblendvb`, `addpd`, `subpd`, `mulpd`,
  `divpd`, `ptest` and `punpcklqdq`, each as `_xx` and `_xm`;
  `cmppd_xxi` with the predicate `FpCmp`, `roundpd_xxi`, `palignr_xxi`,
  `pshufd_xxi`. The newest are SSE4.1 / SSE4.2 (x86-64-v2).
- `no_std` without `alloc`; no dependencies; no `unsafe`.
