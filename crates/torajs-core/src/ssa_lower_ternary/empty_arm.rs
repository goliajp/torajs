//! The two arms lowered into their blocks, an empty array literal arm
//! last and in the other arm's layout.
//!
//! The checker types `c ? [a] : []` as the other arm's array type
//! (`check_type_of_ternary::empty_arm`). An empty literal lowered on
//! its own is an `any` block, which against the other arm's typed
//! block would box both into an `any` join the checker type does not
//! describe. So the other arm lowers first, and the empty one is
//! allocated in its array type. Its value has no effect to order
//! against the other arm, which runs in another block anyway.

use crate::ast::{Expr, ExprId};
use crate::check::Type as CkType;
use crate::check_type_of_ternary::empty_arm::empty_depth;
use crate::ssa::{BlockId, Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_object_lit::declared::DeclaredLit;

/// Lowers `then_branch` into `then_blk` and `else_branch` into
/// `else_blk`: each arm's value and the block it ends in.
pub(super) fn lower_arms(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    (then_branch, then_blk): (ExprId, BlockId),
    (else_branch, else_blk): (ExprId, BlockId),
) -> ((Operand, BlockId), (Operand, BlockId)) {
    match empty_arm(ctx, eid, then_branch, else_branch) {
        Some(true) => {
            let e = lower_arm(ctx, else_branch, else_blk);
            pin_to(ctx, e.0);
            (lower_arm(ctx, then_branch, then_blk), e)
        }
        Some(false) => {
            let t = lower_arm(ctx, then_branch, then_blk);
            pin_to(ctx, t.0);
            (t, lower_arm(ctx, else_branch, else_blk))
        }
        None => {
            let t = lower_arm(ctx, then_branch, then_blk);
            (t, lower_arm(ctx, else_branch, else_blk))
        }
    }
}

fn lower_arm(ctx: &mut LowerCtx<'_>, arm: ExprId, blk: BlockId) -> (Operand, BlockId) {
    ctx.cur_block = blk;
    let v = ctx.lower_expr(arm);
    (v, ctx.cur_block)
}

/// The array literal lowered next is allocated in `other`'s array
/// layout; an arm that lowered to anything else leaves it alone.
fn pin_to(ctx: &mut LowerCtx<'_>, other: Operand) {
    if let ty @ Type::Arr(_) = ctx.operand_ty(&other) {
        ctx.let_declared_obj_layout = Some(DeclaredLit::Arr { ty, ann: None });
    }
}

/// Whether the then arm (true) or the else arm (false) is the one
/// empty literal, plain or cast, of a join the checker typed as an
/// array, or a nullable array, of a known element type.
fn empty_arm(
    ctx: &LowerCtx<'_>,
    eid: ExprId,
    then_branch: ExprId,
    else_branch: ExprId,
) -> Option<bool> {
    let arr = match ctx.expr_types.get(&eid)? {
        CkType::Nullable(inner, _) => &**inner,
        t => t,
    };
    if !matches!(arr, CkType::Array(el) if !matches!(**el, CkType::Any)) {
        return None;
    }
    let empty = |e: ExprId| {
        let e = match ctx.ast.get_expr(e) {
            Expr::As { expr, .. } => *expr,
            _ => e,
        };
        empty_depth(ctx.ast, e).is_some()
    };
    match (empty(then_branch), empty(else_branch)) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}
