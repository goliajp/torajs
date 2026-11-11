//! Operands into registers and results into their homes: a value's own
//! register, a spilled value reloaded into scratch, a spilled alloca's
//! address recomputed, a constant materialized; a result bound for a
//! spill slot staged in scratch and stored.
//!
//! An instruction's result may be homed in the register of an operand
//! it reads for the last time: live ranges put reads before the write
//! of one instruction, so the two never meet (live_ranges.rs). An
//! emitter that writes the result register before it has read every
//! operand (a two-address form moving the left operand in, a zeroing
//! before a compare) checks for that register first.

use torajs_core::ssa::{Operand, ValueId};
use torajs_x86::{
    Cond, Gpr as X, Index, Insn, Mem, Scale, Xmm, jcc_rel8, lea_rm, mov_mi32, mov_mr, mov_ri32,
    mov_rm, mov_rr, mov32_ri, movabs, movapd_xx, movq_xr, movsd_mx, movsd_xm, xor32_rr, xorpd_xx,
};

use super::X86_64;
use super::frame::put;
use super::regs::{gpr, xmm};
use crate::isa::Isa;
use crate::reg::{Fpr, Reg};
use crate::regalloc::Assignment;

/// The integer reserved scratch registers by role (see
/// [`Isa::RESERVED_OP_SCRATCH`]), the same under every x86-64
/// convention.
pub(super) const LHS: X = gpr(X86_64::RESERVED_OP_SCRATCH[0]);
pub(super) const RHS: X = gpr(X86_64::RESERVED_OP_SCRATCH[1]);
pub(super) const TMP: X = gpr(X86_64::RESERVED_OP_SCRATCH[2]);

/// The floating-point reserved scratch registers by role (see
/// [`Isa::FP_RESERVED_OP_SCRATCH`]), which each convention picks among
/// the registers a callee may clobber.
pub(super) trait FpScratch: Isa {
    const FLHS: Xmm = xmm(Self::FP_RESERVED_OP_SCRATCH[0]);
    const FRHS: Xmm = xmm(Self::FP_RESERVED_OP_SCRATCH[1]);
    /// Stages an f64 result bound for a spill slot.
    const FSTAGE: Fpr = Self::FP_RESERVED_OP_SCRATCH[2];
}

impl<C: Isa> FpScratch for C {}

// the fixed operands: dividend and quotient in rax, remainder in rdx,
// a variable shift count in cl
const _: () = assert!(matches!((LHS, RHS, TMP), (X::Rax, X::Rcx, X::Rdx)));

/// The bytes of `insns` in order.
pub(super) fn seq(insns: &[Insn]) -> Vec<u8> {
    insns.iter().flat_map(|i| i.as_bytes()).copied().collect()
}

/// A `j<cond>` over `skipped`, then `skipped`: it runs only where
/// `cond` does not hold.
pub(super) fn unless(code: &mut Vec<u8>, cond: Cond, skipped: &[u8]) {
    let rel = i8::try_from(skipped.len()).expect("a short skip");
    put(code, jcc_rel8(cond, rel));
    code.extend_from_slice(skipped);
}

/// `[rsp + off]`: a spill or alloca slot.
pub(super) fn slot(off: u32) -> Mem {
    Mem::base_disp(X::Rsp, i32::try_from(off).expect("frame below 2 GiB"))
}

pub(super) fn index(g: X) -> Index {
    Index::new(g).expect("rsp holds no operand")
}

/// The slot of a spilled value that holds the value itself (not an
/// alloca's address, which is recomputed instead).
pub(super) fn spilled(op: &Operand, alloc: &Assignment) -> Option<Mem> {
    let Operand::Value(v) = op else { return None };
    match alloc.of(*v) {
        Reg::SpillGpr(off) if alloc.alloca_slot(*v).is_none() => Some(slot(off)),
        Reg::SpillFpr(off) => Some(slot(off)),
        _ => None,
    }
}

/// An integer-class constant as a register holds it: a `ConstI32`
/// sign-extended, `true` as 1, null as 0.
pub(super) fn const_word(op: &Operand) -> Option<i64> {
    match op {
        Operand::ConstI64(c) => Some(*c),
        Operand::ConstI32(c) => Some(i64::from(*c)),
        Operand::ConstBool(b) => Some(i64::from(*b)),
        Operand::ConstPtrNull => Some(0),
        Operand::Value(_) | Operand::ConstF64(_) => None,
    }
}

/// Whether `op` is a double: an f64 constant, or a value homed in an
/// xmm register or an xmm spill slot.
pub(super) fn is_f64(op: &Operand, alloc: &Assignment) -> bool {
    match op {
        Operand::ConstF64(_) => true,
        Operand::Value(v) => matches!(alloc.of(*v), Reg::Fpr(_) | Reg::SpillFpr(_)),
        _ => false,
    }
}

/// A constant a sign-extended 32-bit immediate field holds.
pub(super) fn imm32(op: &Operand) -> Option<i32> {
    const_word(op).and_then(|c| i32::try_from(c).ok())
}

/// `dst = value` in the shortest form: `xor` for zero (it writes the
/// flags), a 32-bit move for a value that zero-extends from 32 bits, a
/// sign-extended 32-bit immediate, else `movabs`.
pub(super) fn load_const(code: &mut Vec<u8>, dst: X, value: i64) {
    let insn = if value == 0 {
        xor32_rr(dst, dst)
    } else if let Ok(u) = u32::try_from(value) {
        mov32_ri(dst, u)
    } else if let Ok(i) = i32::try_from(value) {
        mov_ri32(dst, i)
    } else {
        movabs(dst, value as u64)
    };
    put(code, insn);
}

/// `op` in a general-purpose register: its home, or `scratch` after a
/// reload, an alloca address or a constant.
pub(super) fn gpr_in(code: &mut Vec<u8>, op: &Operand, scratch: X, alloc: &Assignment) -> X {
    let Operand::Value(v) = op else {
        let c = const_word(op).expect("an integer-class operand");
        load_const(code, scratch, c);
        return scratch;
    };
    match alloc.of(*v) {
        Reg::Gpr(g) => gpr(g),
        Reg::SpillGpr(off) => {
            let insn = match alloc.alloca_slot(*v) {
                Some(s) => lea_rm(scratch, slot(s)),
                None => mov_rm(scratch, slot(off)),
            };
            put(code, insn);
            scratch
        }
        other => panic!("ValueId({}) is integer-class but homed in {other:?}", v.0),
    }
}

/// `op` in an xmm register: its home, or `scratch` after a reload or a
/// constant, whose bits pass through `via`.
pub(super) fn xmm_in(
    code: &mut Vec<u8>,
    op: &Operand,
    scratch: Xmm,
    via: X,
    alloc: &Assignment,
) -> Xmm {
    match op {
        Operand::Value(v) => match alloc.of(*v) {
            Reg::Fpr(f) => xmm(f),
            Reg::SpillFpr(off) => {
                put(code, movsd_xm(scratch, slot(off)));
                scratch
            }
            other => panic!("ValueId({}) is f64 but homed in {other:?}", v.0),
        },
        Operand::ConstF64(c) if c.to_bits() == 0 => {
            put(code, xorpd_xx(scratch, scratch));
            scratch
        }
        Operand::ConstF64(c) => {
            load_const(code, via, c.to_bits() as i64);
            put(code, movq_xr(scratch, via));
            scratch
        }
        other => panic!("an f64 operand cannot be {other:?}"),
    }
}

/// Where an integer result goes: its register, or the result scratch
/// register and the slot [`store_gpr`] stores it to.
pub(super) fn def_gpr(alloc: &Assignment, v: ValueId) -> (X, Option<Mem>) {
    let (g, off) = alloc.def_gpr(v, X86_64::RESERVED_OP_SCRATCH[3]);
    (gpr(g), off.map(slot))
}

/// [`def_gpr`] for an f64 result.
pub(super) fn def_xmm<C: Isa>(alloc: &Assignment, v: ValueId) -> (Xmm, Option<Mem>) {
    let (f, off) = alloc.def_fpr(v, C::FSTAGE);
    (xmm(f), off.map(slot))
}

pub(super) fn store_gpr(code: &mut Vec<u8>, dst: X, spill: Option<Mem>) {
    if let Some(m) = spill {
        put(code, mov_mr(m, dst));
    }
}

pub(super) fn store_xmm(code: &mut Vec<u8>, dst: Xmm, spill: Option<Mem>) {
    if let Some(m) = spill {
        put(code, movsd_mx(m, dst));
    }
}

pub(super) fn mov_if(code: &mut Vec<u8>, dst: X, src: X) {
    if dst != src {
        put(code, mov_rr(dst, src));
    }
}

pub(super) fn movapd_if(code: &mut Vec<u8>, dst: Xmm, src: Xmm) {
    if dst != src {
        put(code, movapd_xx(dst, src));
    }
}

/// Whether `op` is the value `r` and shares its home: a coalesced copy,
/// which moves nothing.
pub(super) fn same_home(op: &Operand, r: ValueId, alloc: &Assignment) -> bool {
    matches!(op, Operand::Value(v) if alloc.contains(*v) && alloc.of(*v) == alloc.of(r))
}

/// `r = op` for an integer-class value: a constant or a reload lands in
/// a register result directly, and a constant that fits an immediate
/// goes to a slot result without a register.
pub(super) fn move_gpr(code: &mut Vec<u8>, r: ValueId, op: &Operand, alloc: &Assignment) {
    if same_home(op, r, alloc) {
        return;
    }
    match def_gpr(alloc, r) {
        (_, Some(m)) => match imm32(op) {
            Some(c) => put(code, mov_mi32(m, c)),
            None => {
                let src = gpr_in(code, op, LHS, alloc);
                put(code, mov_mr(m, src));
            }
        },
        (dst, None) => {
            let src = gpr_in(code, op, dst, alloc);
            mov_if(code, dst, src);
        }
    }
}

/// `r = op` for an f64 value.
pub(super) fn move_xmm<C: Isa>(code: &mut Vec<u8>, r: ValueId, op: &Operand, alloc: &Assignment) {
    if same_home(op, r, alloc) {
        return;
    }
    match def_xmm::<C>(alloc, r) {
        (_, Some(m)) => {
            let src = xmm_in(code, op, C::FLHS, LHS, alloc);
            put(code, movsd_mx(m, src));
        }
        (dst, None) => {
            let src = xmm_in(code, op, dst, LHS, alloc);
            movapd_if(code, dst, src);
        }
    }
}

/// The address `ptr + offset`. A spilled alloca folds into `[rsp +
/// slot + offset]`; any other pointer rides its register or `scratch`,
/// with an offset past 32 bits in [`TMP`] as the index.
pub(super) fn addr(
    code: &mut Vec<u8>,
    ptr: &Operand,
    offset: u64,
    scratch: X,
    alloc: &Assignment,
) -> Mem {
    let (base, at) = match ptr {
        Operand::Value(v) if matches!(alloc.of(*v), Reg::SpillGpr(_)) => {
            match alloc.alloca_slot(*v) {
                Some(s) => (X::Rsp, u64::from(s)),
                None => (gpr_in(code, ptr, scratch, alloc), 0),
            }
        }
        _ => (gpr_in(code, ptr, scratch, alloc), 0),
    };
    let off = offset + at;
    match i32::try_from(off) {
        Ok(d) => Mem::base_disp(base, d),
        Err(_) => {
            load_const(code, TMP, off as i64);
            Mem::base_index(base, index(TMP), Scale::X1, 0)
        }
    }
}
