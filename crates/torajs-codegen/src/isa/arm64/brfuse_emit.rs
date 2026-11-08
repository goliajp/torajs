//! A fused compare-and-branch ([`super::brfuse`] picks them) as code:
//! `cmp; b.cond`, or `cbz` / `cbnz` on a compare against zero.

use torajs_core::ssa::{BlockId, IPred, Operand};

use super::brfuse::{FusedCmp, FusedSelPred, invert_ipred};
use super::cmp::{emit_int_nzcv, fpred_to_cond, ipred_to_cond};
use super::operand::{compare_fpr, materialize_operand_gpr};
use super::{BranchFixup, BranchKind, Fixups, OP_SCRATCH_LHS, write_u32};
use crate::isa::arm64::enc::{b_cond_imm19, b_imm26, cb_w, cbnz_x, cbz_x, cmp_x_w_sxtw};
use crate::regalloc::Assignment;

/// Emit the fused form of `CondBr { cond: <tail icmp/fcmp>, .. }`.
///
/// `invert` branches on the compare's logical negation (the layout-
/// driven flip: then-target falls through, so the taken edge is the
/// else-target). Integer predicates invert in the predicate domain
/// (`invert_ipred`, exact — no NaN cases). Float predicates invert in
/// the condition-code domain: AArch64 defines cond bit 0 as the
/// logical negation of the tested condition (b.<cc^1> takes exactly
/// when b.<cc> would not), and that holds for every NZCV state FCMP
/// can produce *including unordered* — so `!(a > b)` lands on b.LE,
/// which does take on NaN, matching the SSA CondBr semantics of a
/// false compare. A ConstI32 zero in the `cbz`/`cbnz` fold takes the
/// W form, which reads only the half an I32 value keeps.
///
/// `else_blk: None` = the else-target is the fall-through block; the
/// trailing unconditional B is skipped.
pub(crate) fn emit_fused_condbr(
    bytes: &mut Vec<u8>,
    fixups: &mut Fixups,
    fc: &FusedCmp,
    invert: bool,
    then_blk: BlockId,
    else_blk: Option<BlockId>,
    alloc: &Assignment,
) {
    let int_pred = match fc.pred {
        FusedSelPred::Int(p) => Some(if invert { invert_ipred(p) } else { p }),
        FusedSelPred::Float(_) => None,
    };
    let zero = super::store_pair::is_zero;
    // (value, zero, branch when the value is zero); `0 >=u v` holds
    // exactly when `v == 0`, `0 <u v` exactly when it is not
    let zero_test = match (int_pred, &fc.lhs, &fc.rhs) {
        _ if fc.test || fc.sext => None,
        (Some(p @ (IPred::Eq | IPred::Ne)), Operand::Value(_), z) if zero(z) => {
            Some((fc.lhs, *z, p == IPred::Eq))
        }
        (Some(p @ (IPred::Eq | IPred::Ne | IPred::Uge | IPred::Ult)), z, Operand::Value(_))
            if zero(z) =>
        {
            Some((fc.rhs, *z, matches!(p, IPred::Eq | IPred::Uge)))
        }
        _ => None,
    };
    if let Some((val, z, on_zero)) = zero_test {
        let rt = materialize_operand_gpr(bytes, &val, OP_SCRATCH_LHS, alloc);
        // branch to then_blk when the cond holds: eq → value == 0 → CBZ
        let x = if on_zero { cbz_x(rt, 0) } else { cbnz_x(rt, 0) };
        let narrow = matches!(z, Operand::ConstI32(_));
        fixups.cond_branch(bytes, if narrow { cb_w(x) } else { x }, then_blk);
    } else {
        let cond = match (int_pred, fc.pred) {
            (Some(p), _) if fc.sext => {
                // x equals the sign extension of its low half
                let rn = materialize_operand_gpr(bytes, &fc.lhs, OP_SCRATCH_LHS, alloc);
                write_u32(bytes, cmp_x_w_sxtw(rn, rn));
                ipred_to_cond(p)
            }
            (Some(p), _) => {
                emit_int_nzcv(bytes, fc, alloc);
                ipred_to_cond(p)
            }
            (None, FusedSelPred::Float(p)) => {
                // The terminator owns both FP scratches here — unlike
                // the Select fuse there are no value arms to clobber,
                // so a ConstF64 operand may ride its GPR carrier into
                // V16/V17 freely.
                compare_fpr(bytes, &fc.lhs, &fc.rhs, alloc);
                fpred_to_cond(p) ^ (invert as u8)
            }
            (None, FusedSelPred::Int(_)) => unreachable!("int_pred is Some for Int"),
        };
        fixups.cond_branch(bytes, b_cond_imm19(cond, 0), then_blk);
    }
    if let Some(else_blk) = else_blk {
        let b_site = bytes.len() as u32;
        fixups.push(BranchFixup {
            site_byte_offset: b_site,
            target_block: else_blk,
            kind: BranchKind::Imm26,
        });
        write_u32(bytes, b_imm26(0));
    }
}
