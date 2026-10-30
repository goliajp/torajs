//! A call through a function face asserted on an `any` value
//! (`(a as () => T)()`, `(f as any as () => T)()`).
//!
//! The assertion promises nothing about the function the value holds:
//! it may take other parameters, or be a `=> void` slot's literal whose
//! native entry releases its value. So the call rides the boxed entry,
//! which unboxes per the function's own face and answers what it
//! returns, and types `any`.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

/// Is `callee` such an assertion? Records call `eid` as typed `any`.
pub(super) fn on_any(checker: &mut Checker, ast: &Ast, eid: ExprId, callee: ExprId) -> bool {
    let asserted = !checker.widen_ret_declared
        && matches!(ast.get_expr(callee), Expr::As { expr, ty_ann }
            if ty_ann != "__nonnull__" && matches!(checker.expr_types.get(expr), Some(Type::Any)));
    if asserted {
        checker.widen_ret_any.insert(eid);
        checker.fn_slot_ret.any.insert(eid);
    }
    asserted
}
