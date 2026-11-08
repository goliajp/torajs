//! Integer arithmetic: the two-address ALU forms, shifts, signed
//! division with the AArch64 results where x86 traps, and the unary
//! operations.

use torajs_core::ssa::{BinOp, Operand, ValueId};
use torajs_x86::{
    Cond, Gpr as X, Insn, Mem, Scale, add_ri, add_rm, add_rr, and_ri, and_rm, and_rr, bsf_rr,
    cmovcc_rr, cmp_ri, cqo, idiv_r, imul_rr, imul_rri, jcc_rel8, jmp_rel8, lea_rm, mov_rr,
    mov32_ri, neg_r, or_ri, or_rm, or_rr, popcnt_rr, sar_rcl, sar_ri, shl_rcl, shl_ri, shr_rcl,
    shr_ri, sub_ri, sub_rm, sub_rr, test_rr, xor_ri, xor_rm, xor_rr, xor32_rr,
};

use super::frame::put;
use super::operand::{
    LHS, RHS, TMP, const_word, def_gpr, gpr_in, imm32, index, load_const, mov_if, seq, spilled,
    store_gpr,
};
use crate::regalloc::Assignment;

/// `r = lhs op rhs` for an integer `op`.
pub(super) fn binop(
    code: &mut Vec<u8>,
    op: BinOp,
    r: ValueId,
    (lhs, rhs): (&Operand, &Operand),
    alloc: &Assignment,
) {
    let (dst, spill) = def_gpr(alloc, r);
    match op {
        BinOp::SDiv | BinOp::SRem => div(code, op == BinOp::SRem, dst, lhs, rhs, alloc),
        BinOp::Shl | BinOp::LShr | BinOp::AShr => shift(code, op, dst, lhs, rhs, alloc),
        _ => alu(code, op, dst, lhs, rhs, alloc),
    }
    store_gpr(code, dst, spill);
}

type Rr = fn(X, X) -> Insn;
type Ri = fn(X, i32) -> Insn;
type Rm = fn(X, Mem) -> Insn;
type R = fn(X) -> Insn;

/// The register, immediate and memory forms of a group-1 operation.
fn forms(op: BinOp) -> (Rr, Ri, Rm) {
    match op {
        BinOp::Add => (add_rr, add_ri, add_rm),
        BinOp::Sub => (sub_rr, sub_ri, sub_rm),
        BinOp::And => (and_rr, and_ri, and_rm),
        BinOp::Or => (or_rr, or_ri, or_rm),
        BinOp::Xor => (xor_rr, xor_ri, xor_rm),
        _ => unreachable!("{op:?} is no group-1 operation"),
    }
}

fn alu(code: &mut Vec<u8>, op: BinOp, dst: X, lhs: &Operand, rhs: &Operand, alloc: &Assignment) {
    if op == BinOp::Mul
        && let Some((x, c)) = const_factor(lhs, rhs)
        && mul_by(code, dst, x, c, alloc)
    {
        return;
    }
    // multiplying commutes: a constant on the left is the immediate too
    if op == BinOp::Mul
        && imm32(rhs).is_none()
        && let Some(c) = imm32(lhs)
    {
        let rm = gpr_in(code, rhs, RHS, alloc);
        put(code, imul_rri(dst, rm, c));
        return;
    }
    let rn = gpr_in(code, lhs, LHS, alloc);
    if let Some(c) = imm32(rhs) {
        // `lea` adds into another register without a move first
        let lea = match op {
            BinOp::Add => Some(c),
            BinOp::Sub => c.checked_neg(),
            _ => None,
        };
        match lea {
            _ if op == BinOp::Mul => put(code, imul_rri(dst, rn, c)),
            Some(d) if dst != rn => put(code, lea_rm(dst, Mem::base_disp(rn, d))),
            _ => {
                mov_if(code, dst, rn);
                put(code, forms(op).1(dst, c));
            }
        }
        return;
    }
    if op != BinOp::Mul
        && let Some(m) = spilled(rhs, alloc)
    {
        mov_if(code, dst, rn);
        put(code, forms(op).2(dst, m));
        return;
    }
    let rm = gpr_in(code, rhs, RHS, alloc);
    let (rn, rm) = right_kept(code, op, dst, rn, rm);
    mov_if(code, dst, rn);
    let insn = match op {
        BinOp::Mul => imul_rr(dst, rm),
        _ => forms(op).0(dst, rm),
    };
    put(code, insn);
}

/// The operands with the right one out of `dst`, which the move of the
/// left one into `dst` would overwrite: a commuting `op` swaps them,
/// a subtraction reads the right one from scratch.
fn right_kept(code: &mut Vec<u8>, op: BinOp, dst: X, rn: X, rm: X) -> (X, X) {
    if dst != rm || dst == rn {
        return (rn, rm);
    }
    if matches!(
        op,
        BinOp::Add | BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor
    ) {
        return (rm, rn);
    }
    put(code, mov_rr(RHS, rm));
    (rn, RHS)
}

/// A `ConstI64` factor on either side and the other operand.
fn const_factor<'a>(lhs: &'a Operand, rhs: &'a Operand) -> Option<(&'a Operand, i64)> {
    match (lhs, rhs) {
        (Operand::ConstI64(c), x) | (x, Operand::ConstI64(c)) => Some((x, *c)),
        _ => None,
    }
}

/// `dst = x * c` without the multiplier where a shift (a power of two)
/// or one `lea` (3, 5, 9) does it; `false` for any other factor.
fn mul_by(code: &mut Vec<u8>, dst: X, x: &Operand, c: i64, alloc: &Assignment) -> bool {
    let scale = match c {
        3 => Scale::X2,
        5 => Scale::X4,
        9 => Scale::X8,
        _ if c > 0 && (c as u64).is_power_of_two() => {
            let rx = gpr_in(code, x, LHS, alloc);
            mov_if(code, dst, rx);
            let k = c.trailing_zeros() as u8;
            if k > 0 {
                put(code, shl_ri(dst, k));
            }
            return true;
        }
        _ => return false,
    };
    let rx = gpr_in(code, x, LHS, alloc);
    put(code, lea_rm(dst, Mem::base_index(rx, index(rx), scale, 0)));
    true
}

/// A shift counts modulo 64, as the hardware and AArch64's register
/// forms do; a variable count goes through cl.
fn shift(code: &mut Vec<u8>, op: BinOp, dst: X, lhs: &Operand, rhs: &Operand, alloc: &Assignment) {
    let (by_imm, by_cl): (fn(X, u8) -> Insn, R) = match op {
        BinOp::Shl => (shl_ri, shl_rcl),
        BinOp::LShr => (shr_ri, shr_rcl),
        _ => (sar_ri, sar_rcl),
    };
    if let Some(c) = const_word(rhs) {
        let rn = gpr_in(code, lhs, LHS, alloc);
        mov_if(code, dst, rn);
        let n = (c & 63) as u8;
        if n > 0 {
            put(code, by_imm(dst, n));
        }
        return;
    }
    // the count first: the left operand may move into the result register
    let rm = gpr_in(code, rhs, RHS, alloc);
    mov_if(code, RHS, rm);
    let rn = gpr_in(code, lhs, LHS, alloc);
    mov_if(code, dst, rn);
    put(code, by_cl(dst));
}

/// `idiv` with the results AArch64's `sdiv` / `msub` give where x86
/// traps: by zero the quotient is 0 and the remainder the dividend; by
/// -1 the quotient is the wrapping negation and the remainder 0.
fn div(code: &mut Vec<u8>, rem: bool, dst: X, lhs: &Operand, rhs: &Operand, alloc: &Assignment) {
    let (zero, neg1) = if rem {
        (mov_rr(TMP, LHS), xor32_rr(TMP, TMP))
    } else {
        (xor32_rr(LHS, LHS), neg_r(LHS))
    };
    let divisor = match const_word(rhs) {
        Some(c @ (0 | -1)) => {
            let rn = gpr_in(code, lhs, LHS, alloc);
            mov_if(code, LHS, rn);
            put(code, if c == 0 { zero } else { neg1 });
            None
        }
        Some(c) => {
            load_const(code, RHS, c);
            Some(RHS)
        }
        None => Some(gpr_in(code, rhs, RHS, alloc)),
    };
    if let Some(rm) = divisor {
        let rn = gpr_in(code, lhs, LHS, alloc);
        mov_if(code, LHS, rn);
        if const_word(rhs).is_some() {
            put(code, cqo());
            put(code, idiv_r(rm));
        } else {
            checked_idiv(code, rm, zero, neg1);
        }
    }
    mov_if(code, dst, if rem { TMP } else { LHS });
}

/// `cqo; idiv rm` behind the two divisors x86 traps on, which take
/// `zero` and `neg1` instead.
fn checked_idiv(code: &mut Vec<u8>, rm: X, zero: Insn, neg1: Insn) {
    let n = seq(&[neg1]);
    let z = seq(&[zero, jmp_rel8(n.len() as i8)]);
    let d = seq(&[cqo(), idiv_r(rm), jmp_rel8((z.len() + n.len()) as i8)]);
    let to_n = seq(&[cmp_ri(rm, -1), jcc_rel8(Cond::E, (d.len() + z.len()) as i8)]);
    put(code, test_rr(rm, rm));
    put(code, jcc_rel8(Cond::E, (to_n.len() + d.len()) as i8));
    for part in [to_n, d, z, n] {
        code.extend(part);
    }
}

/// `r = -op`.
pub(super) fn neg(code: &mut Vec<u8>, r: ValueId, op: &Operand, alloc: &Assignment) {
    let (dst, spill) = def_gpr(alloc, r);
    let rn = gpr_in(code, op, LHS, alloc);
    mov_if(code, dst, rn);
    put(code, neg_r(dst));
    store_gpr(code, dst, spill);
}

/// `r = popcount(op)` (POPCNT is in the x86-64-v2 baseline).
pub(super) fn ctpop(code: &mut Vec<u8>, r: ValueId, op: &Operand, alloc: &Assignment) {
    let (dst, spill) = def_gpr(alloc, r);
    let rn = gpr_in(code, op, LHS, alloc);
    put(code, popcnt_rr(dst, rn));
    store_gpr(code, dst, spill);
}

/// `r = trailing zeros of op`, 64 for zero: `bsf` leaves its result
/// undefined there and sets ZF, so a `cmove` puts the 64 in.
pub(super) fn cttz(code: &mut Vec<u8>, r: ValueId, op: &Operand, alloc: &Assignment) {
    let (dst, spill) = def_gpr(alloc, r);
    let rn = gpr_in(code, op, LHS, alloc);
    put(code, mov32_ri(RHS, 64));
    put(code, bsf_rr(dst, rn));
    put(code, cmovcc_rr(Cond::E, dst, RHS));
    store_gpr(code, dst, spill);
}
