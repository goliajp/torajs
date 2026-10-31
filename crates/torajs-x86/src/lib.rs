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

mod insn;
mod int_mov;
mod mem;
mod reg;

pub use insn::{Insn, patch_rel32};
pub use int_mov::{
    lea_rm, mov_mi32, mov_mr, mov_ri32, mov_rm, mov_rr, mov8_mr, mov16_mr, mov32_mi, mov32_mr,
    mov32_ri, mov32_rm, mov32_rr, movabs, movsxd_rm, movsxd_rr, movzx8_rm, movzx16_rm,
};
pub use mem::Mem;
pub use reg::{Cond, Gpr, Index, Scale, Xmm};
