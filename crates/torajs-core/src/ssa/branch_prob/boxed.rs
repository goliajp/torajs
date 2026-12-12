//! Tests of a boxed value's bits: a pointer's integer view, or its tag
//! bits, compared with a constant.

use crate::ssa::{BinOp, IPred, InstKind, Operand};

use super::defs::{Defs, value_def};
use super::is_const;

/// A compare of `ptrtoint v`, or of its tag bits, with a constant; or
/// an `and` / `or` of two such compares (`depth` bounds the nesting).
pub(super) fn is_boxed_guard(cond: &InstKind, defs: &Defs, depth: u32) -> bool {
    let is_bits = |op: &Operand| matches!(value_def(op, defs), Some(InstKind::PtrToInt(_)));
    match cond {
        InstKind::ICmp(IPred::Eq | IPred::Ne, x, k) if is_const(k, defs) => {
            is_bits(x)
                || matches!(
                    value_def(x, defs),
                    Some(InstKind::BinOp(BinOp::And | BinOp::LShr, w, Operand::ConstI64(_)))
                        if is_bits(w)
                )
        }
        InstKind::BinOp(BinOp::And | BinOp::Or, a, b) if depth > 0 => [a, b]
            .iter()
            .all(|op| value_def(op, defs).is_some_and(|c| is_boxed_guard(c, defs, depth - 1))),
        _ => false,
    }
}

/// `and (icmp eq (lshr (ptrtoint a), 48), K), (icmp eq (lshr (ptrtoint b), 48), K)`.
pub(super) fn is_int_pair_test(cond: &InstKind, defs: &Defs) -> bool {
    let not_a_call_answer = |w: &Operand| match value_def(w, defs) {
        Some(InstKind::PtrToInt(v)) => !matches!(
            value_def(v, defs),
            Some(InstKind::Call(..) | InstKind::CallIndirect(..))
        ),
        _ => false,
    };
    let tag = |op: &Operand| match value_def(op, defs) {
        Some(InstKind::ICmp(IPred::Eq, x, k)) if is_const(k, defs) => matches!(
            value_def(x, defs),
            Some(InstKind::BinOp(BinOp::LShr, w, Operand::ConstI64(48))) if not_a_call_answer(w)
        ),
        _ => false,
    };
    matches!(cond, InstKind::BinOp(BinOp::And, a, b) if tag(a) && tag(b))
}
