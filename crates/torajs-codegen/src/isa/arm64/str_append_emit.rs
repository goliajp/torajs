//! The short-literal append [`super::str_append`] recognizes, opened
//! inline: the literal written into the slack of a cell this reference
//! alone holds, and the plain call for everything else.

use core::mem::offset_of;

use torajs_core::ssa::{Inst, InstKind};
use torajs_rc::HeapHeader;
use torajs_str::layout::{
    STR_DATA_OFF, STR_FLAG_HAS_CAPACITY, STR_FLAG_IS_ASCII, STR_FLAG_IS_LATIN1, STR_LEN_OFF,
    STR_PAD_OFF,
};

use super::rc_dec::{Fix, patch, place, store};
use super::str_append::{Lit, StrAppendLit};
use super::{
    OP_SCRATCH_LHS, OP_SCRATCH_RESULT_GPR, OP_SCRATCH_RHS, OP_SCRATCH_TMP, materialize_const_i64,
    materialize_operand_gpr, write_def_spill_gpr, write_u32,
};
use crate::isa::arm64::enc::{
    add_imm, add_reg_lsl, add_w_imm, and_imm, bl_imm26, cmp_imm, cmp_reg, cmp_w_imm, cond,
    ldr_w_imm12, ldr_x_imm12, logical_imm, lsl_imm, lsr_imm, mov_x_reg, str_w_imm12, strb_w_imm12,
    stur_w_imm9, stur_x_imm9, sturh_w_imm9,
};
use crate::reg::{Gpr, Reg};
use crate::regalloc::Assignment;
use crate::reloc::{CallTarget, Reloc, RelocKind};

// the header is read as one little-endian word: count, tag, flags; the
// tag is not compared, the kernel's contract already makes it a Str
const _: () = assert!(offset_of!(HeapHeader, refcount) == 0);
const _: () = assert!(offset_of!(HeapHeader, type_tag) == 4);
const FLAGS_SHIFT: u32 = offset_of!(HeapHeader, flags) as u32 * 8;
// the expected flags are compared as a 12-bit immediate
const _: () = assert!(STR_FLAG_HAS_CAPACITY < 4096 && STR_FLAG_IS_LATIN1 < 4096);
// the two header words the site reads sit side by side
const _: () = assert!(STR_PAD_OFF == STR_LEN_OFF + 4);
// a one-byte store reaches the data with an unscaled 12-bit offset,
// every wider one with a 9-bit signed one
const _: () = assert!(STR_DATA_OFF + 8 <= 255);

/// The append at `inst`, opened inline; `false` when it is not one.
///
/// ```text
///     cbz   xA, slow
///     ldr   x10, [xA]                     ; count | tag | flags
///     cmp   w10, #1 ; b.ne slow           ; someone else holds it
///     lsr   x10, x10, #48
///     and   x10, x10, #~IS_ASCII          ; ASCII literal only
///     cmp   x10, #flags ; b.ne slow       ; not grown / other width / static / view
///     ldr   w10, [xA, #len] ; ldr w11, [xA, #cap]
///     lsl   x12, x10, #1                  ; UTF-16 only
///     add   x12, x12, #bytes
///     cmp   x12, x11 ; b.hi slow          ; out of room
///     add   x11, xA, x10, lsl #shift
///     <literal bytes into [x11, #data]>
///     add   w10, w10, #units ; str w10, [xA, #len]
///     mov   xD, xA ; b done
/// slow:
///     <store the call saves>
///     mov x0, xA ; mov x1, #bits ; mov x2, #meta ; bl append_lit
///     mov xD, x0
///     <reload them>
/// done:
/// ```
///
/// A cell marked ASCII meets a non-ASCII literal on the slow arm, so
/// the inline arm never has to clear the mark. Only the slow arm pays
/// `saves`, the allocator's call saves for this site.
pub(super) fn try_emit(
    bytes: &mut Vec<u8>,
    relocs: &mut Vec<Reloc>,
    inst: &Inst,
    alloc: &Assignment,
    saves: &[(Reg, u32)],
    op: StrAppendLit,
) -> bool {
    let Some(lit) = op.literal(&inst.kind) else {
        return false;
    };
    let InstKind::Call(fid, args) = &inst.kind else {
        return false;
    };
    let result = inst.result.expect("str_append_lit must have a result");
    let (len, cap, need) = (OP_SCRATCH_RHS, OP_SCRATCH_TMP, OP_SCRATCH_RESULT_GPR);
    let acc = materialize_operand_gpr(bytes, &args[0], OP_SCRATCH_LHS, alloc);
    let mut slow = Vec::new();

    slow.push(place(bytes, Fix::Cbz(acc)));
    write_u32(bytes, ldr_x_imm12(len, acc, 0));
    write_u32(bytes, cmp_w_imm(len, 1));
    slow.push(place(bytes, Fix::Cond(cond::NE)));
    write_u32(bytes, lsr_imm(len, len, FLAGS_SHIFT));
    if lit.ascii {
        let keep = logical_imm(!u64::from(STR_FLAG_IS_ASCII)).expect("one cleared bit encodes");
        write_u32(bytes, and_imm(len, len, keep));
    }
    write_u32(bytes, cmp_imm(len, lit.expected_flags()));
    slow.push(place(bytes, Fix::Cond(cond::NE)));

    let shift = u32::from(!lit.latin1);
    write_u32(bytes, ldr_w_imm12(len, acc, STR_LEN_OFF as u32));
    write_u32(bytes, ldr_w_imm12(cap, acc, STR_PAD_OFF as u32));
    let used = if shift == 0 {
        len
    } else {
        write_u32(bytes, lsl_imm(need, len, shift));
        need
    };
    write_u32(bytes, add_imm(need, used, lit.bytes() as u16));
    write_u32(bytes, cmp_reg(need, cap));
    slow.push(place(bytes, Fix::Cond(cond::HI)));
    write_u32(bytes, add_reg_lsl(cap, acc, len, shift));
    store_literal(bytes, cap, need, lit);
    write_u32(bytes, add_w_imm(len, len, lit.units as u16));
    write_u32(bytes, str_w_imm12(len, acc, STR_LEN_OFF as u32));

    let (dst, spill_off) = alloc.def_gpr(result, OP_SCRATCH_RESULT_GPR);
    if dst != acc {
        write_u32(bytes, mov_x_reg(dst, acc));
    }
    let to_done = place(bytes, Fix::B);

    let slow_at = bytes.len();
    for at in slow {
        patch(bytes, at, slow_at);
    }
    for &(reg, off) in saves {
        store(bytes, reg, off, true);
    }
    if acc != Gpr::X0 {
        write_u32(bytes, mov_x_reg(Gpr::X0, acc));
    }
    materialize_const_i64(bytes, Gpr::X1, lit.bits as i64);
    materialize_const_i64(bytes, Gpr::X2, lit.meta as i64);
    relocs.push(Reloc {
        byte_offset: bytes.len() as u32,
        kind: RelocKind::CallSite {
            target: CallTarget::Func(*fid),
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

/// The literal's bytes at `[at, #STR_DATA_OFF]`, staged through `val`:
/// one store for a power-of-two length, two overlapping ones between.
fn store_literal(bytes: &mut Vec<u8>, at: Gpr, val: Gpr, lit: Lit) {
    let n = lit.bytes() as i32;
    let off = STR_DATA_OFF as i32;
    materialize_const_i64(bytes, val, lit.bits as i64);
    match n {
        1 => write_u32(bytes, strb_w_imm12(val, at, off as u32)),
        2 => write_u32(bytes, sturh_w_imm9(val, at, off)),
        3 => {
            write_u32(bytes, sturh_w_imm9(val, at, off));
            write_u32(bytes, lsr_imm(val, val, 8));
            write_u32(bytes, sturh_w_imm9(val, at, off + 1));
        }
        4 => write_u32(bytes, stur_w_imm9(val, at, off)),
        5..=7 => {
            write_u32(bytes, stur_w_imm9(val, at, off));
            write_u32(bytes, lsr_imm(val, val, (n as u32 - 4) * 8));
            write_u32(bytes, stur_w_imm9(val, at, off + n - 4));
        }
        8 => write_u32(bytes, stur_x_imm9(val, at, off)),
        _ => unreachable!("literal() admits one to eight bytes"),
    }
}

#[cfg(test)]
#[path = "str_append_tests.rs"]
mod tests;
