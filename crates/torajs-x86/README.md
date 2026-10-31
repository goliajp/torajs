# torajs-x86

x86-64 instruction encoder: one `const fn` per instruction form,
returning the encoded bytes as a fixed-size value.

- `no_std` without `alloc`, no dependencies, no `unsafe`
- operand width is in the function name (`mov_rr` 64-bit, `mov32_rr`
  32-bit); registers and memory operands are typed so that forms the
  hardware cannot encode cannot be written (`Index::new(Gpr::Rsp)` is
  `None`, a rip-relative `Mem` has no index)
- REX, ModRM, SIB and the rsp / r12 / rbp / r13 / rip special cases
  are handled inside
- a rip-relative field comes pre-filled with the addend of an
  `R_X86_64_PC32` relocation; `Insn::rel32_at` and
  `Insn::rel32_addend` hand both back, and `patch_rel32` resolves the
  field in place
- covers integer moves, arithmetic, logic, shifts, control flow,
  scalar double-precision SSE (`addsd_xx`, `cvttsd2si_rx`,
  `roundsd_xxi`, …) and 128-bit SIMD (`paddq_xx`, `pcmpgtq_xx`,
  `cmppd_xxi`, `pshufd_xxi`, …), nothing above the x86-64-v2 level

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
