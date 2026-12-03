//! The arguments of an optional call `f?.(args)` whose callee may be
//! nullish.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

/// Check the arguments of `callee?.(args)`. A callee typed `F | null`
/// or `F | undefined` with `F` a function type is called through `F`
/// on the non-nullish arm, so the arguments are checked against its
/// signature exactly as a plain call of that callee is; the call's
/// value stays `any` (it is `undefined` on the other arm). Any other
/// callee only types its arguments.
pub(crate) fn check_opt_args(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: ExprId,
    callee_ty: &Type,
    args: &Vec<ExprId>,
) -> Result<(), String> {
    if matches!(callee_ty, Type::Nullable(f, _) if matches!(**f, Type::Function(..))) {
        return super::check(checker, ast, eid, &callee, args).map(|_| ());
    }
    for &a in args {
        checker.type_of(ast, a)?;
    }
    Ok(())
}

/// `o.m?.(args)`, spelled as the member call it is. A callee that is a
/// method by name (the class-method rewrite left an identifier there)
/// has no value to test, so the call is the plain one; otherwise the
/// callee's type decides, as for any optional call.
pub(crate) fn check_opt_member_call(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: ExprId,
    args: &Vec<ExprId>,
) -> Result<Type, String> {
    let mut e = callee;
    while let Expr::As { expr, .. } = ast.get_expr(e) {
        e = *expr;
    }
    if matches!(ast.get_expr(e), Expr::Ident(_) | Expr::UndefSlot(_)) {
        return super::check(checker, ast, eid, &callee, args);
    }
    crate::check_type_of_misc::check_opt_call(checker, ast, eid, callee, args)
}

/// An `Expr::Call`: one recorded as an optional call on a member is
/// typed by its callee ([`check_opt_member_call`]), every other call by
/// [`super::check`].
pub(crate) fn check_call_expr(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: &ExprId,
    args: &Vec<ExprId>,
) -> Result<Type, String> {
    if !ast.optchain.callee_calls.is_empty() && ast.optchain.callee_calls.contains(&eid) {
        return check_opt_member_call(checker, ast, eid, *callee, args);
    }
    super::check(checker, ast, eid, callee, args)
}
