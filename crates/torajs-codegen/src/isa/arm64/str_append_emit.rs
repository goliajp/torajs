//! The short-literal append [`super::str_append`] recognizes, opened
//! inline: the literal written into the slack of a cell this reference
//! alone holds, and the plain call for everything else.

use core::mem::offset_of;

use torajs_abi::HeapHeader;
use torajs_abi::str::{
    STR_DATA_OFF, STR_FLAG_HAS_CAPACITY, STR_FLAG_IS_ASCII, STR_FLAG_IS_LATIN1, STR_LEN_OFF,
    STR_PAD_OFF,
};
use torajs_core::ssa::{FuncId, Inst, InstKind};

use super::cold_tail::ColdTail;
use super::rc_dec::{Fix, patch, place, store};
use super::str_append::{Lit, StrAppendLit};
use super::{
    OP_SCRATCH_LHS, OP_SCRATCH_RESULT_GPR, OP_SCRATCH_RHS, OP_SCRATCH_TMP, materialize_const_i64,
    materialize_operand_gpr, write_def_spill_gpr, write_u32,
};
use crate::isa::arm64::enc::{
    add_reg_lsl, add_w_imm, and_imm, bl_imm26, cmp_imm, cmp_w_imm, cond, eor_imm, ldr_w_imm12,
    ldr_x_imm12, logical_imm, lsr_imm, mov_x_reg, str_w_imm12, strb_w_imm12, stur_w_imm9,
    stur_x_imm9, sturh_w_imm9, sub_imm, sub_reg_lsl, tst_imm,
};
use crate::reg::{Gpr, Reg};
use crate::regalloc::Assignment;
use crate::reloc::{AsmCallTarget as CallTarget, AsmReloc as Reloc, AsmRelocKind as RelocKind};

// the header is read as one little-endian word: count, tag, flags; the
// tag is not compared, the kernel's contract already makes it a Str
const _: () = assert!(offset_of!(HeapHeader, refcount) == 0);
const _: () = assert!(offset_of!(HeapHeader, type_tag) == 4);
const FLAGS_SHIFT: u32 = offset_of!(HeapHeader, flags) as u32 * 8;
// the expected flags are compared as a 12-bit immediate
const _: () = assert!(STR_FLAG_HAS_CAPACITY < 4096 && STR_FLAG_IS_LATIN1 < 4096);
// `tst` of the count (bits 0..32) and the flags (bits 48..64): 48 ones
// rotated right by 16
const COUNT_AND_FLAGS: (u32, u32, u32) = (1, 16, 47);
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
///     sub   x10, x10, #1                  ; count 1 leaves zero
///     eor   x10, x10, #flags << 48        ; the expected flags too
///     tst   x10, #count | flags ; b.ne slow
///     ldr   w10, [xA, #len] ; ldr w11, [xA, #cap]
///     sub   x12, x11, x10, lsl #1         ; UTF-16 only
///     cmp   x12, #bytes ; b.lt slow       ; out of room
///     add   x11, xA, x10, lsl #shift
///     ldr   x12, =bits
///     <literal bytes into [x11, #data]>
///     add   w10, w10, #units ; str w10, [xA, #len]
///     mov   xD, xA
/// done:
///     ...
/// slow:                                   ; after the function's last block
///     <store the call saves>
///     mov x0, xA ; mov x1, #bits ; mov x2, #meta ; bl append_lit
///     mov xD, x0
///     <reload them>
///     b done
/// ```
///
/// The count and flags are checked apart (`cmp w10, #1`, then the flags
/// shifted down and compared) where the expected flags are no logical
/// immediate or the literal is ASCII. A cell marked ASCII meets a
/// non-ASCII literal on the slow arm, so the inline arm never has to
/// clear the mark. Only the slow arm pays `saves`, the allocator's call
/// saves for this site. With `tail` off the slow arm stays in place,
/// behind a branch over it, and the literal is built with moves.
pub(super) fn try_emit(
    bytes: &mut Vec<u8>,
    relocs: &mut Vec<Reloc>,
    (inst, saves): (&Inst, &[(Reg, u32)]),
    alloc: &Assignment,
    op: StrAppendLit,
    tail: &mut ColdTail,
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
    check_header(bytes, &mut slow, len, lit);

    let shift = u32::from(!lit.latin1);
    write_u32(bytes, ldr_w_imm12(len, acc, STR_LEN_OFF as u32));
    write_u32(bytes, ldr_w_imm12(cap, acc, STR_PAD_OFF as u32));
    // both are zero-extended words: the signed difference is exact
    write_u32(bytes, sub_reg_lsl(need, cap, len, shift));
    write_u32(bytes, cmp_imm(need, lit.bytes() as u16));
    slow.push(place(bytes, Fix::Cond(cond::LT)));
    write_u32(bytes, add_reg_lsl(cap, acc, len, shift));
    store_literal(bytes, tail, cap, need, lit);
    write_u32(bytes, add_w_imm(len, len, lit.units as u16));
    write_u32(bytes, str_w_imm12(len, acc, STR_LEN_OFF as u32));

    let (dst, spill_off) = alloc.def_gpr(result, OP_SCRATCH_RESULT_GPR);
    if dst != acc {
        write_u32(bytes, mov_x_reg(dst, acc));
    }
    let call = |code: &mut Vec<u8>, relocs: &mut Vec<Reloc>| {
        slow_arm(code, relocs, (acc, dst), saves, (*fid).fid(), lit);
    };
    if tail.is_on() {
        tail.arm(slow, bytes.len(), call);
    } else {
        let to_done = place(bytes, Fix::B);
        let slow_at = bytes.len();
        for at in slow {
            patch(bytes, at, slow_at);
        }
        call(bytes, relocs);
        let done_at = bytes.len();
        patch(bytes, to_done, done_at);
    }
    write_def_spill_gpr(bytes, spill_off, dst);
    true
}

/// The header word in `hdr` checked against a count of one and the
/// literal's expected flags, each mismatch a branch pushed on `slow`.
fn check_header(bytes: &mut Vec<u8>, slow: &mut Vec<(usize, Fix)>, hdr: Gpr, lit: Lit) {
    let flags = u64::from(lit.expected_flags()) << FLAGS_SHIFT;
    if let Some(f) = logical_imm(flags).filter(|_| !lit.ascii) {
        // a count of 0 borrows and leaves the low word nonzero
        write_u32(bytes, sub_imm(hdr, hdr, 1));
        write_u32(bytes, eor_imm(hdr, hdr, f));
        let (n, immr, imms) = COUNT_AND_FLAGS;
        write_u32(bytes, tst_imm(hdr, n, immr, imms));
        slow.push(place(bytes, Fix::Cond(cond::NE)));
        return;
    }
    write_u32(bytes, cmp_w_imm(hdr, 1));
    slow.push(place(bytes, Fix::Cond(cond::NE)));
    write_u32(bytes, lsr_imm(hdr, hdr, FLAGS_SHIFT));
    if lit.ascii {
        let keep = logical_imm(!u64::from(STR_FLAG_IS_ASCII)).expect("one cleared bit encodes");
        write_u32(bytes, and_imm(hdr, hdr, keep));
    }
    write_u32(bytes, cmp_imm(hdr, lit.expected_flags()));
    slow.push(place(bytes, Fix::Cond(cond::NE)));
}

/// The kernel call for everything the inline arm turns away: `acc` in,
/// the result to `dst`, `saves` stored around it.
fn slow_arm(
    code: &mut Vec<u8>,
    relocs: &mut Vec<Reloc>,
    (acc, dst): (Gpr, Gpr),
    saves: &[(Reg, u32)],
    fid: FuncId,
    lit: Lit,
) {
    for &(reg, off) in saves {
        store(code, reg, off, true);
    }
    if acc != Gpr::X0 {
        write_u32(code, mov_x_reg(Gpr::X0, acc));
    }
    materialize_const_i64(code, Gpr::X1, lit.bits as i64);
    materialize_const_i64(code, Gpr::X2, lit.meta as i64);
    relocs.push(Reloc {
        byte_offset: code.len() as u32,
        kind: RelocKind::CallSite {
            target: CallTarget::Func(fid),
        },
    });
    write_u32(code, bl_imm26(0));
    // before the reload: a saved register may be x0 itself
    if dst != Gpr::X0 {
        write_u32(code, mov_x_reg(dst, Gpr::X0));
    }
    for &(reg, off) in saves {
        store(code, reg, off, false);
    }
}

/// The literal's bytes at `[at, #STR_DATA_OFF]`, staged through `val`:
/// one store for a power-of-two length, two overlapping ones between.
fn store_literal(bytes: &mut Vec<u8>, tail: &mut ColdTail, at: Gpr, val: Gpr, lit: Lit) {
    let n = lit.bytes() as i32;
    let off = STR_DATA_OFF as i32;
    tail.const_x(bytes, val, lit.bits);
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
