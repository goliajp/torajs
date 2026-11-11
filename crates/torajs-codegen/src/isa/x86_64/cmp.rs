//! Floating-point arithmetic, integer and floating-point compares into
//! a 0 / 1 value, and the conditional select.

use torajs_core::ssa::{BinOp, FPred, IPred, Operand, Type, ValueId};
use torajs_x86::{
    Cond, Insn, Mem, Xmm, addsd_xm, addsd_xx, and32_rr, cmovcc_rr, cmp_ri, cmp_rm, cmp_rr,
    cmp32_ri, cmp32_rm, cmp32_rr, divsd_xm, divsd_xx, movapd_xx, movzx8_rr, mulsd_xm, mulsd_xx,
    or32_rr, setcc8_r, subsd_xm, subsd_xx, test_rr, test32_rr, ucomisd_xm, ucomisd_xx, xor32_rr,
};

use super::frame::put;
use super::operand::{
    FpScratch, LHS, RHS, TMP, def_gpr, def_xmm, gpr_in, imm32, mov_if, movapd_if, seq, spilled,
    store_gpr, store_xmm, unless, xmm_in,
};
use crate::isa::Isa;
use crate::regalloc::Assignment;

/// An f64 right operand: an xmm register, or its spill slot read in
/// place.
enum Src {
    X(Xmm),
    M(Mem),
}

fn fp_src<C: Isa>(code: &mut Vec<u8>, op: &Operand, alloc: &Assignment) -> Src {
    match spilled(op, alloc) {
        Some(m) => Src::M(m),
        None => Src::X(xmm_in(code, op, C::FRHS, RHS, alloc)),
    }
}

type Xx = fn(Xmm, Xmm) -> Insn;
type Xm = fn(Xmm, Mem) -> Insn;

/// `r = lhs op rhs` for `FAdd` / `FSub` / `FMul` / `FDiv`.
pub(super) fn fp_binop<C: Isa>(
    code: &mut Vec<u8>,
    op: BinOp,
    r: ValueId,
    (lhs, rhs): (&Operand, &Operand),
    alloc: &Assignment,
) {
    let (xx, xm): (Xx, Xm) = match op {
        BinOp::FAdd => (addsd_xx, addsd_xm),
        BinOp::FSub => (subsd_xx, subsd_xm),
        BinOp::FMul => (mulsd_xx, mulsd_xm),
        _ => (divsd_xx, divsd_xm),
    };
    let (dst, spill) = def_xmm::<C>(alloc, r);
    let mut rn = xmm_in(code, lhs, C::FLHS, LHS, alloc);
    let mut src = fp_src::<C>(code, rhs, alloc);
    // a result in the right operand's register would be overwritten by
    // the move: an add or a multiply swaps the operands, a subtract or a
    // divide reads the right one from scratch
    if let Src::X(rm) = src
        && rm == dst
        && rn != dst
    {
        if matches!(op, BinOp::FAdd | BinOp::FMul) {
            (rn, src) = (rm, Src::X(rn));
        } else {
            put(code, movapd_xx(C::FRHS, rm));
            src = Src::X(C::FRHS);
        }
    }
    movapd_if(code, dst, rn);
    put(
        code,
        match src {
            Src::X(rm) => xx(dst, rm),
            Src::M(m) => xm(dst, m),
        },
    );
    store_xmm(code, dst, spill);
}

fn ipred_cond(p: IPred) -> Cond {
    match p {
        IPred::Eq => Cond::E,
        IPred::Ne => Cond::Ne,
        IPred::Slt => Cond::L,
        IPred::Sgt => Cond::G,
        IPred::Sle => Cond::Le,
        IPred::Sge => Cond::Ge,
        IPred::Ult => Cond::B,
        IPred::Uge => Cond::Ae,
    }
}

/// `r = lhs pred rhs` as 0 / 1. The result register is zeroed before
/// the compare, so `setcc` writing its low byte leaves the whole value;
/// when it is also an operand's register, which the compare still
/// reads, `movzx` widens the byte after `setcc` instead.
/// A `ConstI32` on either side compares the low 32 bits only, as on
/// AArch64: an I32 value's upper half is not kept canonical.
pub(super) fn icmp(
    code: &mut Vec<u8>,
    pred: IPred,
    r: ValueId,
    (lhs, rhs): (&Operand, &Operand),
    alloc: &Assignment,
) {
    let narrow = matches!(lhs, Operand::ConstI32(_)) || matches!(rhs, Operand::ConstI32(_));
    let (dst, spill) = def_gpr(alloc, r);
    let rn = gpr_in(code, lhs, LHS, alloc);
    let (compare, rm) = if let Some(c) = imm32(rhs) {
        // `test x, x` sets every flag `cmp x, 0` does
        let insn = match (c, narrow) {
            (0, false) => test_rr(rn, rn),
            (0, true) => test32_rr(rn, rn),
            (c, false) => cmp_ri(rn, c),
            (c, true) => cmp32_ri(rn, c),
        };
        (insn, None)
    } else if let Some(m) = spilled(rhs, alloc) {
        (
            if narrow {
                cmp32_rm(rn, m)
            } else {
                cmp_rm(rn, m)
            },
            None,
        )
    } else {
        let rm = gpr_in(code, rhs, RHS, alloc);
        (
            if narrow {
                cmp32_rr(rn, rm)
            } else {
                cmp_rr(rn, rm)
            },
            Some(rm),
        )
    };
    let read = dst == rn || Some(dst) == rm;
    if !read {
        put(code, xor32_rr(dst, dst));
    }
    put(code, compare);
    put(code, setcc8_r(ipred_cond(pred), dst));
    if read {
        put(code, movzx8_rr(dst, dst));
    }
    store_gpr(code, dst, spill);
}

/// `r = lhs pred rhs` for f64s as 0 / 1. `ucomisd` reports unordered as
/// ZF = PF = CF = 1, so the ordered predicates read "above" (CF = 0)
/// with the operands swapped for less-than, `One` is plain "not equal"
/// and `Oeq` / `Une` also test parity, the way LLVM lowers them.
pub(super) fn fcmp<C: Isa>(
    code: &mut Vec<u8>,
    pred: FPred,
    r: ValueId,
    (lhs, rhs): (&Operand, &Operand),
    alloc: &Assignment,
) {
    let (a, b) = match pred {
        FPred::Olt | FPred::Ole => (rhs, lhs),
        _ => (lhs, rhs),
    };
    let (dst, spill) = def_gpr(alloc, r);
    let ra = xmm_in(code, a, C::FLHS, LHS, alloc);
    let src = fp_src::<C>(code, b, alloc);
    put(code, xor32_rr(dst, dst));
    let parity = match pred {
        FPred::Oeq => Some((Cond::E, Cond::Np, and32_rr as fn(_, _) -> Insn)),
        FPred::Une => Some((Cond::Ne, Cond::P, or32_rr as fn(_, _) -> Insn)),
        _ => None,
    };
    if parity.is_some() {
        put(code, xor32_rr(TMP, TMP));
    }
    put(
        code,
        match src {
            Src::X(rb) => ucomisd_xx(ra, rb),
            Src::M(m) => ucomisd_xm(ra, m),
        },
    );
    match parity {
        Some((c, p, join)) => {
            put(code, setcc8_r(c, dst));
            put(code, setcc8_r(p, TMP));
            put(code, join(dst, TMP));
        }
        None => {
            let c = match pred {
                FPred::Ogt | FPred::Olt => Cond::A,
                FPred::Oge | FPred::Ole => Cond::Ae,
                _ => Cond::Ne,
            };
            put(code, setcc8_r(c, dst));
        }
    }
    store_gpr(code, dst, spill);
}

/// `r = cond ? then_op : else_op`. The condition is tested once both
/// arms are in registers (a constant arm's `xor` writes the flags); an
/// integer result takes `cmov`, an f64 one a branch around a move.
pub(super) fn select<C: Isa>(
    code: &mut Vec<u8>,
    ty: Type,
    r: ValueId,
    (cond, then_op, else_op): (&Operand, &Operand, &Operand),
    alloc: &Assignment,
) {
    if ty == Type::F64 {
        let (dst, spill) = def_xmm::<C>(alloc, r);
        let ra = xmm_in(code, then_op, C::FLHS, LHS, alloc);
        let rb = xmm_in(code, else_op, C::FRHS, RHS, alloc);
        let rc = gpr_in(code, cond, TMP, alloc);
        if dst == ra {
            put(code, test_rr(rc, rc));
            unless(code, Cond::Ne, &seq(&[movapd_xx(dst, rb)]));
        } else {
            movapd_if(code, dst, rb);
            put(code, test_rr(rc, rc));
            unless(code, Cond::E, &seq(&[movapd_xx(dst, ra)]));
        }
        store_xmm(code, dst, spill);
        return;
    }
    let (dst, spill) = def_gpr(alloc, r);
    let ra = gpr_in(code, then_op, LHS, alloc);
    let rb = gpr_in(code, else_op, RHS, alloc);
    let rc = gpr_in(code, cond, TMP, alloc);
    put(code, test_rr(rc, rc));
    if dst == ra {
        put(code, cmovcc_rr(Cond::E, dst, rb));
    } else {
        mov_if(code, dst, rb);
        put(code, cmovcc_rr(Cond::Ne, dst, ra));
    }
    store_gpr(code, dst, spill);
}
