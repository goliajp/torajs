//! Calls whose result may be the generic immortal undefined cell.

use crate::ast::{Expr, ExprId};
use crate::ssa_lower::LowerCtx;

/// A call through `callee` may answer the generic immortal cell.
pub(super) fn call_answers_cell(ctx: &LowerCtx<'_>, callee: ExprId) -> bool {
    matches!(
        ctx.ast.get_expr(callee),
        // `pop` / `shift` on an empty array answer undefined the
        // same way a miss does, and `at` is here because it takes
        // the same out-of-range exit under another spelling. A
        // pointer-shaped element slot spells it with the generic
        // immortal cell.
        Expr::Member { obj, name } if matches!(name.as_str(), "find" | "findLast" | "pop" | "shift" | "at")
            && super::heap_elem_array(ctx, *obj)
    )
    // 403-03 — a call whose callee's fn-typed return was
    // upgraded from an `any` binding (`effective_ret_ty`):
    // coerce_to_ret answers the sentinel for a non-callable
    // box, so calling the RESULT must arm the guard.
    || ret_upgraded_from_any_binding(ctx, callee)
}

/// 403-03 — does `callee` name a FnDecl whose declared fn-typed
/// return got the `effective_ret_ty` any-binding upgrade? Such a fn
/// can hand back the undefined sentinel (`coerce_to_ret`'s
/// Any→Closure arm), so its call result is an undefable-heap source.
/// Same predicate pair the upgrade itself uses — the two sites must
/// answer alike or the guard misses exactly the returns that need it.
fn ret_upgraded_from_any_binding(ctx: &LowerCtx<'_>, callee: ExprId) -> bool {
    let Expr::Ident(n) = ctx.ast.get_expr(callee) else {
        return false;
    };
    ctx.ast.stmts.iter().any(|s| {
        matches!(s,
            crate::ast::Stmt::FnDecl { name, params, return_type, body, .. }
            if name == n
                && return_type.as_deref().is_some_and(crate::ast::is_fn_like_ann)
                && crate::ssa_lower_body_returns_closure::body_returns_any_binding(
                    ctx.ast, params, body))
    })
}
