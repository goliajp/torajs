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
  `movabs`, `mov_rm`, `mov_mr`, `mov32_rm`, `mov32_mr`; and `lea_rm`.
- Immediate, 16-bit and 8-bit stores and widening loads: `mov_mi32`,
  `mov32_mi`, `mov16_mr`, `mov8_mr`, `movzx8_rm`, `movzx16_rm`,
  `movsxd_rr`, `movsxd_rm`.
- `no_std` without `alloc`; no dependencies; no `unsafe`.
