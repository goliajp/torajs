//! The view store [`super::str_assign_view`] recognizes, opened inline:
//! a short view on the stack copied over the slot's old cell when this
//! reference alone holds it, with the plain call as the slow arm.

use core::mem::offset_of;

use torajs_abi::HeapHeader;
use torajs_abi::str::{
    STR_FLAG_IS_ASCII, STR_FLAG_IS_LATIN1, STR_LEN_OFF, STR_PAD_OFF, STR_POOL_MIN_PAYLOAD,
    STR_POOL_MIN_TAG, SUBSTR_LEN_OFF, SUBSTR_OFFSET_OFF, SUBSTR_PARENT_OFF,
};
use torajs_core::ssa::{Inst, InstKind, Operand};

use super::str_append_substr::VIEW_REACH;
use super::str_append_substr_emit::copy_short;
use super::str_assign_view::StrAssignView;
use crate::isa::arm64::enc::{
    add_reg, and_imm, bl_imm26, cmp_imm, cmp_reg, cmp_w_imm, cond, ldr_w_imm12, ldr_x_imm12,
    logical_imm, lsr_imm, mov_x_reg, orr_imm, str_w_imm12, sturh_w_imm9, tst_imm,
};
use crate::isa::arm64::operand::access_base;
use crate::isa::arm64::rc_dec::{Fix, patch, place, store};
use crate::isa::arm64::{
    OP_SCRATCH_LHS, OP_SCRATCH_RESULT_GPR, OP_SCRATCH_RHS, OP_SCRATCH_TMP, materialize_operand_gpr,
    write_def_spill_gpr, write_u32,
};
use crate::reg::{Gpr, Reg};
use crate::regalloc::Assignment;
use crate::reloc::{AsmCallTarget as CallTarget, AsmReloc as Reloc, AsmRelocKind as RelocKind};

// the header is read as one little-endian word: count, tag, flags
const _: () = assert!(offset_of!(HeapHeader, refcount) == 0);
const FLAGS_OFF: i32 = offset_of!(HeapHeader, flags) as i32;
const FLAGS_SHIFT: u32 = FLAGS_OFF as u32 * 8;
const _: () = assert!(STR_FLAG_IS_LATIN1 < 4096 && STR_POOL_MIN_TAG < 4096);
const MAX_INLINE_BYTES: u16 = STR_POOL_MIN_PAYLOAD as u16;

/// The store at `inst`, opened inline; `false` when it is not one, or
/// when its view is not one the frame holds (the plain call then).
///
/// ```text
///     cbz   xA, slow
///     ldr   x11, [xV, #parent] ; ldr x12, [xV, #len] ; ldr x16, [xV, #offset]
///     ldr   x10, [xA] ; cmp w10, #1 ; b.ne slow       ; someone else holds it
///     lsr   x10, x10, #48
///     and   x17, x10, #~IS_ASCII
///     cmp   x17, #IS_LATIN1 ; b.ne slow               ; grown / UTF-16 / static / view
///     ldr   w17, [xA, #cap] ; cmp x17, #MIN_TAG ; b.ne slow ; not the smallest class
///     cmp   x11, xA ; b.eq slow                       ; a view of the cell itself
///     cmp   x12, #16 ; b.hi slow                      ; past the class
///     ldr   x17, [x11] ; lsr x17, x17, #48
///     tst   x17, #IS_LATIN1 ; b.eq slow               ; a UTF-16 parent
///     and   x10, x17, #IS_ASCII ; orr x10, x10, #IS_LATIN1 ; the parent's ASCII mark
///     add   x11, x11, x16                             ; the view's bytes, past the header
///     str   w12, [xA, #len] ; strh w10, [xA, #flags]
///     mov   x16, xA
///     <copy x12 bytes, 0..=16, from [x11, #16] to [x16, #16]>
///     mov   xD, xA ; b done
/// slow:
///     <store the call saves>
///     mov x17, xV ; mov x0, xA ; mov x1, x17 ; bl assign_view
///     mov xD, x0
///     <reload them>
/// done:
/// ```
///
/// Nothing is written before the last check passes, so the slow arm
/// meets the cell as it was.
pub(crate) fn try_emit(
    bytes: &mut Vec<u8>,
    relocs: &mut Vec<Reloc>,
    inst: &Inst,
    alloc: &Assignment,
    saves: &[(Reg, u32)],
    op: StrAssignView,
) -> bool {
    if !op.matches(&inst.kind) {
        return false;
    }
    let InstKind::Call(fid, args) = &inst.kind else {
        return false;
    };
    if !matches!(args[1], Operand::Value(v) if alloc.alloca_slot(v).is_some()) {
        return false;
    }
    let result = inst.result.expect("str_assign_view must have a result");
    let (flags, parent, n) = (OP_SCRATCH_RHS, OP_SCRATCH_TMP, OP_SCRATCH_RESULT_GPR);
    let (t0, t1) = (Gpr::X16, Gpr::X17);
    let old = materialize_operand_gpr(bytes, &args[0], OP_SCRATCH_LHS, alloc);
    // a view in a spilled frame slot is read off SP
    let (view, at) = access_base(bytes, &args[1], t1, alloc, VIEW_REACH);
    let at = at as u32;
    let mut slow = Vec::new();

    slow.push(place(bytes, Fix::Cbz(old)));
    write_u32(
        bytes,
        ldr_x_imm12(parent, view, at + SUBSTR_PARENT_OFF as u32),
    );
    write_u32(bytes, ldr_x_imm12(n, view, at + SUBSTR_LEN_OFF as u32));
    write_u32(bytes, ldr_x_imm12(t0, view, at + SUBSTR_OFFSET_OFF as u32));
    write_u32(bytes, ldr_x_imm12(flags, old, 0));
    write_u32(bytes, cmp_w_imm(flags, 1));
    slow.push(place(bytes, Fix::Cond(cond::NE)));
    write_u32(bytes, lsr_imm(flags, flags, FLAGS_SHIFT));
    let not_ascii = logical_imm(!u64::from(STR_FLAG_IS_ASCII)).expect("one cleared bit encodes");
    write_u32(bytes, and_imm(t1, flags, not_ascii));
    write_u32(bytes, cmp_imm(t1, STR_FLAG_IS_LATIN1));
    slow.push(place(bytes, Fix::Cond(cond::NE)));
    write_u32(bytes, ldr_w_imm12(t1, old, STR_PAD_OFF as u32));
    write_u32(bytes, cmp_imm(t1, STR_POOL_MIN_TAG as u16));
    slow.push(place(bytes, Fix::Cond(cond::NE)));
    write_u32(bytes, cmp_reg(parent, old));
    slow.push(place(bytes, Fix::Cond(cond::EQ)));
    write_u32(bytes, cmp_imm(n, MAX_INLINE_BYTES));
    slow.push(place(bytes, Fix::Cond(cond::HI)));
    write_u32(bytes, ldr_x_imm12(t1, parent, 0));
    write_u32(bytes, lsr_imm(t1, t1, FLAGS_SHIFT));
    let latin1 = logical_imm(u64::from(STR_FLAG_IS_LATIN1)).expect("one bit encodes");
    let (tn, tr, ts) = latin1;
    write_u32(bytes, tst_imm(t1, tn, tr, ts));
    slow.push(place(bytes, Fix::Cond(cond::EQ)));
    let ascii = logical_imm(u64::from(STR_FLAG_IS_ASCII)).expect("one bit encodes");
    write_u32(bytes, and_imm(flags, t1, ascii));
    write_u32(bytes, orr_imm(flags, flags, latin1));
    write_u32(bytes, add_reg(parent, parent, t0));
    write_u32(bytes, str_w_imm12(n, old, STR_LEN_OFF as u32));
    write_u32(bytes, sturh_w_imm9(flags, old, FLAGS_OFF));
    write_u32(bytes, mov_x_reg(t0, old));
    copy_short(bytes, parent, t0, n, flags, t1);

    let (dst, spill_off) = alloc.def_gpr(result, OP_SCRATCH_RESULT_GPR);
    if dst != old {
        write_u32(bytes, mov_x_reg(dst, old));
    }
    let to_done = place(bytes, Fix::B);

    let slow_at = bytes.len();
    for at in slow {
        patch(bytes, at, slow_at);
    }
    for &(reg, off) in saves {
        store(bytes, reg, off, true);
    }
    // the view's home may be x0, and a spilled view's scratch was
    // reused above: stage it in x17 before x0 is written
    let view = materialize_operand_gpr(bytes, &args[1], t1, alloc);
    if view != t1 {
        write_u32(bytes, mov_x_reg(t1, view));
    }
    if old != Gpr::X0 {
        write_u32(bytes, mov_x_reg(Gpr::X0, old));
    }
    write_u32(bytes, mov_x_reg(Gpr::X1, t1));
    relocs.push(Reloc {
        byte_offset: bytes.len() as u32,
        kind: RelocKind::CallSite {
            target: CallTarget::Func((*fid).fid()),
        },
    });
    write_u32(bytes, bl_imm26(0));
    // before the reload: a saved register may be x0 itself
    if dst != Gpr::X0 {
        write_u32(bytes, mov_x_reg(dst, Gpr::X0));
    }
    for &(reg, off) in saves {
        store(bytes, reg, off, false);
    }

    let done_at = bytes.len();
    patch(bytes, to_done, done_at);
    write_def_spill_gpr(bytes, spill_off, dst);
    true
}

#[cfg(test)]
#[path = "str_assign_view_tests.rs"]
mod tests;
