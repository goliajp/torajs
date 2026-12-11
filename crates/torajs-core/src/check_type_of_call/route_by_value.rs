//! Member calls the runtime's method dispatcher answers: the receiver
//! types as `any`, or it is a built-in constructor or namespace object
//! reached as a value.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

/// A method call whose receiver decides the callee at run time.
///
/// An `any` receiver absorbs every call and answers `any`. A built-in
/// object held in a binding (`const Q = Promise; Q.resolve(1)`) is
/// called the same way: §13.3.6.2 reads the member off the value and
/// calls it with that value as `this`, and the binding may hold a
/// subclass constructor assigned later. The member table's signature
/// for such a read describes the answer of one overload, so neither
/// its arity nor its parameter types are enforced on the way in.
///
/// The second case records the callee as `any`: the lowering's
/// any-method lane keys on that record.
///
/// Runs before every route that matches a callee by its spelling;
/// after the class-method demotion, so that a class instance behind
/// `any` keeps its rewrite.
pub(super) fn try_route(
    checker: &mut Checker,
    ast: &Ast,
    callee: &ExprId,
    args: &[ExprId],
) -> Option<Result<Type, String>> {
    let Expr::Member { obj, .. } = ast.get_expr(*callee) else {
        return None;
    };
    let held = match checker.type_of(ast, *obj) {
        Ok(Type::Any) => false,
        Ok(Type::Object(ns)) if has_value_cell(ns) && !spells_builtin(checker, ast, *obj) => true,
        _ => return None,
    };
    for a in args {
        if let Err(e) = checker.type_of(ast, *a) {
            return Some(Err(e));
        }
    }
    if held {
        checker.expr_types.insert(*callee, Type::Any);
    }
    Some(Ok(Type::Any))
}

/// The built-in objects whose bare name reads as a boxed runtime
/// cell: every constructor with a prototype tag, and the four
/// namespace objects.
fn has_value_cell(ns: &str) -> bool {
    matches!(ns, "Math" | "JSON" | "Reflect" | "console")
        || crate::ssa_lower_member_builtin_namespace::proto_method_tag(ns).is_some()
}

/// Whether `obj` is the built-in's own name, bound by nothing in the
/// program: the spelling the static routes match.
fn spells_builtin(checker: &Checker, ast: &Ast, obj: ExprId) -> bool {
    matches!(ast.get_expr(obj), Expr::Ident(n)
        if checker.lookup(n).is_none() && !checker.globals.contains_key(n.as_str()))
}
