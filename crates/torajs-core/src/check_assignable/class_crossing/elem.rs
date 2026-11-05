//! An element stored into an array of a class type. The checker reads
//! the receiver of an array method resolved (`N[]` as an array of
//! `N`'s field struct), so the parameter that takes the element no
//! longer names the class a crossing is told by; the pairing is taken
//! from the receiver's type as the program wrote it.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

/// The element type `param` stands for as the program wrote it, when
/// `callee` is a method of an array whose class-typed elements resolve
/// to `param`; for a callback `param`, its face with each slot the walk
/// hands an element (or the array) spelled the same way.
pub(crate) fn written_param(
    checker: &Checker,
    ast: &Ast,
    callee: ExprId,
    param: &Type,
) -> Option<Type> {
    let Expr::Member { obj, .. } = ast.get_expr(callee) else {
        return None;
    };
    let Some(Type::Array(e)) = checker.expr_types.get(obj) else {
        return None;
    };
    if !super::class_leaf(e) {
        return None;
    }
    let resolved = crate::check::resolve_class_ref(
        e,
        &checker.class_structs,
        &checker.aliases,
        &checker.generic_alias_decls,
    );
    if resolved == *param {
        return Some((**e).clone());
    }
    let Type::Function(ps, ret) = param else {
        return None;
    };
    let array = Type::Array(Box::new(resolved.clone()));
    let written = |p: &Type| match p {
        p if *p == resolved => Some((**e).clone()),
        p if *p == array => Some(Type::Array(e.clone())),
        _ => None,
    };
    if !ps.iter().any(|p| written(p).is_some()) {
        return None;
    }
    let ps = ps.iter().map(|p| written(p).unwrap_or_else(|| p.clone()));
    Some(Type::Function(ps.collect(), ret.clone()))
}

/// Whether `to` and `from` are both class types under arrays and
/// nullables: the pairing a crossing is noted for.
pub(crate) fn class_pair(to: &Type, from: &Type) -> bool {
    super::class_leaf(to) && super::class_leaf(from)
}
