//! The slot type of a typed array literal: the anchor element's type,
//! widened the way every element the literal holds can be stored.

use crate::ast::{Ast, Expr, ExprId};
use crate::ssa::Type;
use crate::ssa_lower::LowerCtx;

/// The element a no-spread literal's slot type anchors on: the first
/// that is neither an empty array literal nor a syntactic nullish
/// constant. `None` when every element is one of those.
///
/// RFC 20260714-dstr-residual — a syntactic nullish constant
/// (`undefined` ident / `null` literal, incl. elision holes) must not
/// anchor the literal: `[undefined, "z"]` anchored Ptr and stored the
/// Str sibling raw (read answered the pointer as a number —
/// silent-wrong). Skipping realizes chunk 807's documented invariant
/// (the Str sentinel lane assumed a Str anchor, which only held with
/// the string first). Shape-matched, not type-matched: a void-call
/// element stays probe-eligible so evaluation order holds.
pub(crate) fn anchor_index(ast: &Ast, element_ids: &[ExprId]) -> Option<usize> {
    element_ids.iter().position(|e| match ast.get_expr(*e) {
        Expr::Array(els) => !els.is_empty(),
        Expr::Ident(n) => n != "undefined",
        Expr::Null => false,
        _ => true,
    })
}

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
