//! The cell calls [`super::cell`] recognizes, opened inline: a pop
//! from or a push onto the size class row of the thread cache, with the
//! plain call as the slow arm.

use torajs_abi::tlab::{
    FREE_LINK_OFF, N_CLASSES, SPILL_AT, TLAB_ROW_LEN_OFF, TLAB_ROW_STRIDE, TLAB_ROWS_OFFSET,
};
use torajs_core::ssa::{FuncId, Inst, InstKind, Operand};

use super::cell::CellOps;
use super::rc_dec::{Fix, patch, place, store};
use super::refs::emit_adrp_add_pair;
use super::{
    OP_SCRATCH_LHS, OP_SCRATCH_RESULT_GPR, OP_SCRATCH_RHS, OP_SCRATCH_TMP, materialize_const_i64,
    materialize_operand_gpr, write_def_spill_gpr, write_u32,
};
use crate::isa::arm64::enc::{
    add_imm, bl_imm26, ldp_x_off, ldr_x_imm12, mov_x_reg, stp_x_off, str_x_imm12, sub_imm,
};
use crate::reg::{Gpr, Reg};
use crate::regalloc::Assignment;
use crate::reloc::{AsmCallTarget as CallTarget, AsmReloc as Reloc, AsmRelocKind as RelocKind};

// a row never holds more than SPILL_AT blocks, so its length has
// this bit set exactly when it is full
const FULL_BIT: u32 = SPILL_AT.trailing_zeros();
const _: () = assert!(SPILL_AT.is_power_of_two());
const _: () = assert!(TLAB_ROWS_OFFSET == 0);
const _: () = assert!(TLAB_ROW_STRIDE == 16 && TLAB_ROW_LEN_OFF == 8);
// every row is one ldp / stp signed offset from the cache
const _: () = assert!((N_CLASSES - 1) * TLAB_ROW_STRIDE <= 504);
// the link word is one scaled ldr / str offset from the block
const _: () = assert!(FREE_LINK_OFF.is_multiple_of(8) && FREE_LINK_OFF < 8 * 4096);

/// The cell call at `inst`, opened inline; `false` when it is not one.
///
/// ```text
/// alloc:                              free:
///     adrp+add x9, tlab                   adrp+add x9, tlab
///     ldp   xD, x10, [x9, #row[c]]        ldp   x10, x11, [x9, #row[c]]
///     cbz   xD, slow                      tbnz  x11, #FULL_BIT, slow
///     ldr   x11, [xD, #link]              str   x10, [xP, #link]
///     sub   x10, x10, #1                  add   x11, x11, #1
///     stp   x11, x10, [x9, #row[c]]       stp   xP, x11, [x9, #row[c]]
///     b     done                          b     done
/// slow:                               slow:
///     <store the call saves>              <store the call saves>
///     mov x0, #n ; bl obj_alloc           mov x0, xP ; mov x1, #n
///     mov xD, x0                          bl obj_drop_sized
///     <reload them>                       <reload them>
/// done:                               done:
/// ```
///
/// The slow arm is the call this replaces — an empty row refills and
/// a full one spills inside the allocator — so only it pays `saves`,
/// the allocator's call saves for this site.
pub(super) fn try_emit(
    bytes: &mut Vec<u8>,
    relocs: &mut Vec<Reloc>,
    inst: &Inst,
    alloc: &Assignment,
    saves: &[(Reg, u32)],
    cells: CellOps,
) -> bool {
    let Some(class) = cells.inline_class(&inst.kind) else {
        return false;
    };
    let InstKind::Call(fid, args) = &inst.kind else {
        return false;
    };
    let (tlab, len, link) = (OP_SCRATCH_LHS, OP_SCRATCH_RHS, OP_SCRATCH_TMP);
    let row_off = (class as usize * TLAB_ROW_STRIDE) as i32;
    match args.as_slice() {
        [Operand::ConstI64(n)] => {
            let result = inst.result.expect("obj_alloc must have a result");
            let (dst, spill_off) = alloc.def_gpr(result, OP_SCRATCH_RESULT_GPR);
            emit_adrp_add_pair(
                bytes,
                relocs,
                tlab,
                crate::reloc::CodeRef::Helper(crate::reloc::CodegenHelper::Tlab),
            );
            write_u32(bytes, ldp_x_off(dst, len, tlab, row_off));
            let to_slow = place(bytes, Fix::Cbz(dst));
            write_u32(bytes, ldr_x_imm12(link, dst, FREE_LINK_OFF as u32));
            write_u32(bytes, sub_imm(len, len, 1));
            write_u32(bytes, stp_x_off(link, len, tlab, row_off));
            let to_done = place(bytes, Fix::B);
            let slow_at = bytes.len();
            patch(bytes, to_slow, slow_at);
            emit_saves(bytes, saves, true);
            materialize_const_i64(bytes, Gpr::X0, *n);
            emit_bl(bytes, relocs, (*fid).fid());
            // before the reload: a saved register may be x0 itself
            if dst != Gpr::X0 {
                write_u32(bytes, mov_x_reg(dst, Gpr::X0));
            }
            emit_saves(bytes, saves, false);
            let done_at = bytes.len();
            patch(bytes, to_done, done_at);
            write_def_spill_gpr(bytes, spill_off, dst);
        }
        [p, Operand::ConstI64(n)] => {
            let ptr = materialize_operand_gpr(bytes, p, OP_SCRATCH_RESULT_GPR, alloc);
            let head = len;
            let len = link;
            emit_adrp_add_pair(
                bytes,
                relocs,
                tlab,
                crate::reloc::CodeRef::Helper(crate::reloc::CodegenHelper::Tlab),
            );
            write_u32(bytes, ldp_x_off(head, len, tlab, row_off));
            let to_slow = place(bytes, Fix::Tbnz(len, FULL_BIT));
            write_u32(bytes, str_x_imm12(head, ptr, FREE_LINK_OFF as u32));
            write_u32(bytes, add_imm(len, len, 1));
            write_u32(bytes, stp_x_off(ptr, len, tlab, row_off));
            let to_done = place(bytes, Fix::B);
            let slow_at = bytes.len();
            patch(bytes, to_slow, slow_at);
            emit_saves(bytes, saves, true);
            if ptr != Gpr::X0 {
                write_u32(bytes, mov_x_reg(Gpr::X0, ptr));
            }
            materialize_const_i64(bytes, Gpr::X1, *n);
            emit_bl(bytes, relocs, (*fid).fid());
            emit_saves(bytes, saves, false);
            let done_at = bytes.len();
            patch(bytes, to_done, done_at);
        }
        _ => unreachable!("inline_class admitted a call of another shape"),
    }
    true
}

fn emit_saves(bytes: &mut Vec<u8>, saves: &[(Reg, u32)], save: bool) {
    for &(reg, off) in saves {
        store(bytes, reg, off, save);
    }
}

fn emit_bl(bytes: &mut Vec<u8>, relocs: &mut Vec<Reloc>, fid: FuncId) {
    relocs.push(Reloc {
        byte_offset: bytes.len() as u32,
        kind: RelocKind::CallSite {
            target: CallTarget::Func(fid),
        },
    });
    write_u32(bytes, bl_imm26(0));
}

#[cfg(test)]
#[path = "cell_emit_tests.rs"]
mod tests;
