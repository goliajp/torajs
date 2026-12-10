//! A binding initialized with a builtin method value (`const m = s.slice`).

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

/// The checker mirror of the lowering's mint gate (`ssa_lower_member
/// ::try_lower_str_method_value`): init is a Member read whose
/// receiver types to a builtin prototype family (String / Number /
/// Boolean) and whose own type is a Function, and the name interns
/// to a builtin method id with a spec meta row.
pub(super) fn is_builtin_mv_init(checker: &mut Checker, ast: &Ast, init: ExprId) -> bool {
    let Expr::Member { obj, name } = ast.get_expr(init) else {
        return false;
    };
    // A namespace static (`const f = String.fromCharCode`) is the
    // other half of the family — same reified-cell lowering, same
    // reason its signature must not gate the call.
    if let Expr::Ident(ns) = ast.get_expr(*obj)
        && torajs_rc::ns_static::ns_static_id(ns, name) >= 0
        && matches!(checker.type_of(ast, init), Ok(Type::Function(..)))
    {
        return true;
    }
    let recv_ok = checker
        .type_of(ast, *obj)
        .is_ok_and(|t| crate::ssa_lower_member::mv_family_of_checker_ty(&t).is_some());
    if !recv_ok || !matches!(checker.type_of(ast, init), Ok(Type::Function(..))) {
        return false;
    }
    let mid = torajs_rc::any_method_id(name);
    mid != torajs_rc::ANY_METHOD_UNKNOWN && torajs_rc::any_method_meta(mid).is_some()
}
