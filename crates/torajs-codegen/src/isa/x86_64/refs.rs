//! An address-of instruction as one rip-relative `lea`, its field
//! recorded as a [`RelocKind::Pc32`] against [`address_ref`]'s
//! symbol and pre-filled with the addend, -4.

use torajs_core::ssa::Inst;
use torajs_x86::{Mem, lea_rm};

use super::frame::put;
use super::operand::{def_gpr, store_gpr};
use crate::regalloc::Assignment;
use crate::reloc::{AsmReloc as Reloc, AsmRelocKind as RelocKind, address_ref};

/// Emits `inst` when it takes a symbol's address; `false`, with
/// nothing written, when it does not.
pub(super) fn emit(
    (code, relocs): (&mut Vec<u8>, &mut Vec<Reloc>),
    inst: &Inst,
    alloc: &Assignment,
) -> bool {
    let Some(target_sym) = address_ref(&inst.kind) else {
        return false;
    };
    let r = inst.result.expect("an address-of instruction has a result");
    let (dst, spill) = def_gpr(alloc, r);
    let insn = lea_rm(dst, Mem::rip(0));
    let field = code.len() + usize::from(insn.rel32_at().expect("a rip-relative field"));
    relocs.push(Reloc {
        byte_offset: u32::try_from(field).expect("a body below 4 GiB"),
        kind: RelocKind::Pc32 { target_sym },
    });
    put(code, insn);
    store_gpr(code, dst, spill);
    true
}
