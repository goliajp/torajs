//! The arguments of an optional call `f?.(args)` whose callee may be
//! nullish.

use crate::ast::{Ast, ExprId};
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
