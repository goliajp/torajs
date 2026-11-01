//! An element stored into an array of a class type. The checker reads
//! the receiver of an array method resolved (`N[]` as an array of
//! `N`'s field struct), so the parameter that takes the element no
//! longer names the class a crossing is told by; the pairing is taken
//! from the receiver's type as the program wrote it.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

/// The element type `param` stands for as the program wrote it, when
/// `callee` is a method of an array whose class-typed elements resolve
/// to `param`.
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
    (resolved == *param).then(|| (**e).clone())
}

/// Whether `to` and `from` are both class types under arrays and
/// nullables: the pairing a crossing is noted for.
pub(crate) fn class_pair(to: &Type, from: &Type) -> bool {
    super::class_leaf(to) && super::class_leaf(from)
}
