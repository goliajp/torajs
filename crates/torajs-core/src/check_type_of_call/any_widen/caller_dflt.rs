//! A widened parameter whose default only the caller can run: a nested
//! function's default reading the enclosing function's locals
//! (`function f(x: number = k + 1)` inside a body declaring `k`). The
//! clone has no guard for it, and every call of such a declaration is
//! made from the list it is declared in (the pad reads the same names
//! there), so the call evaluates the default for a run-time `undefined`
//! itself: the argument becomes `v === undefined ? <default> : v`
//! (`check_monomorph::any_fn_param::keep_caller_defaults`).

use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check::{Checker, Type};

/// Whether the call `eid` may hand its `any` argument `i` to the clone
/// of `callee` taking that parameter, typed `param_ty`, as `any`: not a
/// slot that keeps the caller-side coerce, and, when the parameter's
/// default stays with the caller, an argument read by name (the call
/// reads it twice) and a default that types here.
pub(super) fn admits(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: &str,
    (param_ty, i): (&Type, usize),
) -> bool {
    if super::scalar_keep::keeps_scalar_coerce(ast, eid, callee, param_ty) {
        return false;
    }
    let Some(d) = kept_default(ast, callee, i) else {
        return true;
    };
    let Expr::Call { args, .. } = ast.get_expr(eid) else {
        return false;
    };
    args.get(i).is_some_and(|&a| read_name(ast, a).is_some()) && checker.type_of(ast, d).is_ok()
}

/// The default of `callee`'s caller-visible parameter `i` that stays
/// with the caller (`any_fn_param::caller_kept`).
pub(crate) fn kept_default(ast: &Ast, callee: &str, i: usize) -> Option<ExprId> {
    let params = ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl { name, params, .. } if name == callee => Some(params),
        _ => None,
    })?;
    let visible = crate::check_monomorph::any_fn_param::visible_params(ast, callee, params);
    crate::check_monomorph::any_fn_param::caller_kept(ast, callee, params, *visible.get(i)?)
}

/// The name argument `a` reads, `v` or `v as T`, with the node reading it.
pub(crate) fn read_name(ast: &Ast, a: ExprId) -> Option<(&str, ExprId)> {
    let a = match ast.get_expr(a) {
        Expr::As { expr, .. } => *expr,
        _ => a,
    };
    match ast.get_expr(a) {
        Expr::Ident(n) => Some((n, a)),
        _ => None,
    }
}
