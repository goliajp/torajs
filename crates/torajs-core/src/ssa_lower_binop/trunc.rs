//! Operands whose Number value reaches only a ToInt32 / ToUint32
//! truncation (§7.1.6, §7.1.7). Truncation maps -0 and +0 to the same
//! integer, so under it a `*` whose only reason to compute in f64 is
//! the -0 it may mint keeps the integer path. The exact window still
//! applies: a product that may leave ±2^53 rounds in f64 before the
//! truncation, and integer arithmetic would skip that rounding.
//!
//! The mark starts at the truncating operators — the bitwise binary
//! six, unary `~`, and the `Math.imul` / `Math.clz32` arguments — and
//! passes down through `+ - * %`, unary `-` and `as`, each of which
//! answers values the truncation equates when handed -0 instead of +0.
//! Marks are keyed by the operand's ExprId and live only while that
//! operand is being lowered.

use crate::ast::{BinOp as AstBinOp, ExprId, UnaryOp};
use crate::ssa::Operand;
use crate::ssa_lower::LowerCtx;

/// `op` truncates both of its operands.
pub(crate) fn truncates(op: AstBinOp) -> bool {
    matches!(
        op,
        AstBinOp::BitAnd
            | AstBinOp::BitOr
            | AstBinOp::BitXor
            | AstBinOp::Shl
            | AstBinOp::Shr
            | AstBinOp::UShr
    )
}

/// `op`, when its own result is truncated, lets its operands' ±0
/// collapse too.
pub(crate) fn passes(op: AstBinOp) -> bool {
    matches!(
        op,
        AstBinOp::Add | AstBinOp::Sub | AstBinOp::Mul | AstBinOp::Mod
    )
}

/// The expression `e` is an operand whose value is only truncated.
pub(crate) fn consumed(ctx: &LowerCtx<'_>, e: ExprId) -> bool {
    ctx.binop.trunc_operands.contains(&e)
}

/// Lowers `e` through `lower`, marked as truncated when `mark`.
pub(crate) fn operand<'a>(
    ctx: &mut LowerCtx<'a>,
    mark: bool,
    e: ExprId,
    lower: impl FnOnce(&mut LowerCtx<'a>) -> Operand,
) -> Operand {
    let added = mark && ctx.binop.trunc_operands.insert(e);
    let v = lower(ctx);
    if added {
        ctx.binop.trunc_operands.remove(&e);
    }
    v
}

/// The unary `op` over `expr` (the operand of the unary expression
/// `eid`).
pub(crate) fn lower_unary(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    op: UnaryOp,
    expr: ExprId,
) -> Operand {
    let mark = matches!(op, UnaryOp::BitNot) || (matches!(op, UnaryOp::Neg) && consumed(ctx, eid));
    operand(ctx, mark, expr, |ctx| ctx.lower_unary(op, expr))
}

/// The cast `inner as ann` (the expression `eid`).
pub(crate) fn lower_as(ctx: &mut LowerCtx<'_>, eid: ExprId, inner: ExprId, ann: &str) -> Operand {
    let mark = consumed(ctx, eid);
    operand(ctx, mark, inner, |ctx| ctx.lower_as_cast(eid, inner, ann))
}
