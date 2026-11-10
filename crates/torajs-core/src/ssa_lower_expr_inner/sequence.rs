//! The comma operator (§13.16).

use crate::ast::ExprId;
use crate::ssa::Operand;
use crate::ssa_lower::LowerCtx;

/// V3-18 m1.h.6 — comma operator: lower left for side effects, drop
/// the result if non-Copy heap, then return the right operand's
/// value. Drop emission keeps the refcount math sane on heap-typed
/// left expressions.
pub(super) fn lower_sequence(
    ctx: &mut LowerCtx,
    eid: ExprId,
    left: ExprId,
    right: ExprId,
) -> Operand {
    let l = ctx.lower_expr(left);
    // Rotation 326 — the discarded left is only released when its
    // value is an owned temp. The unconditional type-shaped drop
    // stole an ident-bound borrow's stake: `void D` (Sequence via
    // the §13.5.2 desugar) dec'd the class-object cell the tag
    // registry still points at — one line was enough to underflow
    // every class object it named.
    ctx.release_owned_temp(left, &l);
    // a discarded comma discards its right operand too: an assignment
    // there mints no consumer stake (`for (…; k++, x = s + k)` leaked
    // one string per iteration)
    let saved = ctx.discarded_stmt_expr;
    if saved == Some(eid) {
        ctx.discarded_stmt_expr = Some(right);
    }
    let r = ctx.lower_expr(right);
    ctx.discarded_stmt_expr = saved;
    r
}
