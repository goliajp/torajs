//! An empty array literal joined with an array-typed operand.
//!
//! An array literal with no elements has nothing to take an element
//! type from, so it takes the one beside it: an element of an array
//! literal does this already (`[[], [1]]`), and so does the arm of a
//! conditional. Under strict null checks TS types `[]` as `never[]`,
//! a subtype of every `T[]`, so `c ? [a] : []` is `T[]` and
//! `c ? xs : []` over `xs: T[] | undefined` is `T[] | undefined`.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};
use crate::check_stmt_let_decl::apply_contextual_array_ann_store;

/// The array depth of `eid` when it is an array literal holding only
/// empty array literals, down to any depth (`[]` is 1, `[[]]` 2).
pub(crate) fn empty_depth(ast: &Ast, eid: ExprId) -> Option<usize> {
    let Expr::Array(els) = ast.get_expr(eid) else {
        return None;
    };
    els.iter()
        .try_fold(1, |d, &el| Some(d.max(empty_depth(ast, el)? + 1)))
}

/// The join of two operands when exactly one is an empty literal (by
/// [`empty_depth`]) and the other's type is an array, or a nullable
/// array, of a known element type at least that deep. The literal
/// records the array type. None otherwise, the join then is the usual
/// one: an `any[]` operand already is what the literal types.
pub(crate) fn join(
    checker: &mut Checker,
    ast: &Ast,
    (a, a_ty): (ExprId, &Type),
    (b, b_ty): (ExprId, &Type),
) -> Option<Type> {
    let (empty, depth, other) = match (empty_depth(ast, a), empty_depth(ast, b)) {
        (Some(d), None) => (a, d, b_ty),
        (None, Some(d)) => (b, d, a_ty),
        _ => return None,
    };
    let arr = match other {
        Type::Nullable(inner, _) => &**inner,
        t => t,
    };
    let Type::Array(elem) = arr else {
        return None;
    };
    if matches!(**elem, Type::Any)
        || array_depth(arr) < depth
        || checker.expr_types.get(&empty) == Some(arr)
    {
        return None;
    }
    apply_contextual_array_ann_store(checker, ast, empty, arr);
    Some(other.clone())
}

fn array_depth(t: &Type) -> usize {
    match t {
        Type::Array(el) => 1 + array_depth(el),
        _ => 0,
    }
}
