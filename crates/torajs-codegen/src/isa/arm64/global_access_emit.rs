//! The planned folds of [`super::global_access`] as code: `ADRP` into
//! the address's register, and each access carrying the page offset.

use torajs_core::ssa::{Inst, InstKind, Operand, Type};

use super::global_access::Access;
use super::operand::{materialize_operand_fpr, materialize_operand_gpr, operand_is_f64};
use super::{
    FP_SCRATCH_LHS, FP_SCRATCH_RESULT, OP_SCRATCH_LHS, OP_SCRATCH_RESULT_GPR, OP_SCRATCH_RHS,
    write_def_spill_fpr, write_def_spill_gpr, write_u32,
};
use crate::isa::arm64::enc::{adrp, ldr_d_imm12, ldr_x_imm12, str_d_imm12, str_x_imm12};
use crate::reg::Gpr;
use crate::regalloc::Assignment;
use crate::reloc::{AsmReloc as Reloc, AsmRelocKind as RelocKind};

/// A paged address: `ADRP` alone into the address's register.
pub(super) fn emit_paged(
    bytes: &mut Vec<u8>,
    relocs: &mut Vec<Reloc>,
    inst: &Inst,
    sym: &crate::reloc::CodeRef,
    alloc: &Assignment,
) {
    let r = inst.result.expect("GlobalRef must have result");
    let (dst, spill_off) = alloc.def_gpr(r, OP_SCRATCH_RESULT_GPR);
    emit_page(bytes, relocs, dst, sym);
    write_def_spill_gpr(bytes, spill_off, dst);
}

/// The register holding the page an access reads through: the paged
/// address's, or `fresh` after an `ADRP` into it.
fn page_base(
    bytes: &mut Vec<u8>,
    relocs: &mut Vec<Reloc>,
    acc: &Access,
    fresh: Gpr,
    alloc: &Assignment,
) -> Gpr {
    match acc.page {
        Some(p) => materialize_operand_gpr(bytes, &Operand::Value(p), fresh, alloc),
        None => {
            emit_page(bytes, relocs, fresh, &acc.sym);
            fresh
        }
    }
}

/// `ADRP base, page(sym)` with its `Page21` reloc; the access that
/// follows carries the `PageOff12`.
fn emit_page(bytes: &mut Vec<u8>, relocs: &mut Vec<Reloc>, base: Gpr, sym: &crate::reloc::CodeRef) {
    relocs.push(Reloc {
        byte_offset: bytes.len() as u32,
        kind: RelocKind::Page21 {
            target_sym: sym.clone(),
        },
    });
    write_u32(bytes, adrp(base, 0));
}

fn emit_access(
    bytes: &mut Vec<u8>,
    relocs: &mut Vec<Reloc>,
    word: u32,
    sym: &crate::reloc::CodeRef,
) {
    relocs.push(Reloc {
        byte_offset: bytes.len() as u32,
        kind: RelocKind::PageOff12 {
            target_sym: sym.clone(),
        },
    });
    write_u32(bytes, word);
}

/// Emit a planned access: the address page into a base register (or
/// the paged address's own), then the load or store with the page
/// offset as its immediate. Register choices mirror `emit_load` /
/// `emit_store`.
pub(super) fn emit(
    bytes: &mut Vec<u8>,
    relocs: &mut Vec<Reloc>,
    inst: &Inst,
    acc: &Access,
    alloc: &Assignment,
) {
    let sym = &acc.sym;
    match &inst.kind {
        InstKind::Load(ty, _, _) => {
            let vid = inst.result.expect("Load must have result");
            if *ty == Type::F64 {
                let (dst, spill_off) = alloc.def_fpr(vid, FP_SCRATCH_RESULT);
                let base = page_base(bytes, relocs, acc, OP_SCRATCH_LHS, alloc);
                emit_access(bytes, relocs, ldr_d_imm12(dst, base, 0), sym);
                write_def_spill_fpr(bytes, spill_off, dst);
            } else {
                let (dst, spill_off) = alloc.def_gpr(vid, OP_SCRATCH_RESULT_GPR);
                let base = page_base(bytes, relocs, acc, dst, alloc);
                emit_access(bytes, relocs, ldr_x_imm12(dst, base, 0), sym);
                write_def_spill_gpr(bytes, spill_off, dst);
            }
        }
        InstKind::Store(val, _, _) => {
            let word = if super::store_pair::zero_word(val) {
                let base = page_base(bytes, relocs, acc, OP_SCRATCH_RHS, alloc);
                str_x_imm12(Gpr::XZR, base, 0)
            } else if operand_is_f64(val, alloc) {
                let rs = materialize_operand_fpr(bytes, val, FP_SCRATCH_LHS, OP_SCRATCH_LHS, alloc);
                let base = page_base(bytes, relocs, acc, OP_SCRATCH_RHS, alloc);
                str_d_imm12(rs, base, 0)
            } else {
                let rs = materialize_operand_gpr(bytes, val, OP_SCRATCH_LHS, alloc);
                let base = page_base(bytes, relocs, acc, OP_SCRATCH_RHS, alloc);
                str_x_imm12(rs, base, 0)
            };
            emit_access(bytes, relocs, word, sym);
        }
        _ => unreachable!("global_access plans only loads and stores"),
    }
}
