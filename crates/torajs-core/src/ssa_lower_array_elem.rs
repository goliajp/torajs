//! The slot type of a typed array literal: the anchor element's type,
//! widened the way every element the literal holds can be stored.

use crate::ast::{Expr, ExprId};
use crate::ssa::Type;
use crate::ssa_lower::LowerCtx;

pub(crate) fn compute_elem_ty(
    ctx: &LowerCtx<'_>,
    anchor_ty: Type,
    eid: ExprId,
    element_ids: &[ExprId],
) -> Type {
    let mut elem_ty = anchor_ty;
    if elem_ty == Type::I64
        && ctx
            .num_f64_slots
            .elem_is_f64(&crate::num_width::SlotKey::Anon(eid.0))
    {
        elem_ty = Type::F64;
    }
    // A Substr anchor (`[s[1], ...]`) never mints an Arr<Substr> —
    // array slots hold owned Str; the element loop materializes
    // every view (`materialize_substr_elem`).
    if elem_ty == Type::Substr {
        elem_ty = Type::Str;
    }
    // A function-typed array is read as closure cells (`fs.map(g)`
    // loads each slot as a closure), so a bare function address does
    // not anchor the slot: when every element is a function the
    // element loop can turn into its canonical cell, the slots hold
    // cells.
    if let Type::FnSig(sig) = elem_ty
        && element_ids.iter().all(|&e| fn_cell_elem(ctx, e))
    {
        elem_ty = Type::Closure(sig);
    }
    elem_ty
}

/// Does element `e` lower to a closure cell, or to the address of a
/// function the element loop maps to its canonical cell?
fn fn_cell_elem(ctx: &LowerCtx<'_>, e: ExprId) -> bool {
    matches!(
        ctx.ast.get_expr(e),
        Expr::ArrowFn { .. } | Expr::Closure { .. }
    ) || crate::ssa_lower_call_fn_cell::is_static_fn_choice(ctx, e)
}
