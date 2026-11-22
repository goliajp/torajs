//! Receiver-type predicates of the demotion decision: which checked
//! receiver types make a name-based class-method rewrite wrong.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::Type;

/// Builtin container / primitive types whose method calls must never
/// dispatch to a same-named user-class method. Primitives (Number /
/// Boolean / BigInt) were previously omitted on the "no false-reject
/// evidence" assumption; test262 evidence (a probe:
/// `class X { toString() { … } }` then `(3).toString()` /
/// `"hi".toString()` / `true.toString()`) shows the same shape does
/// silent-reject on them — the speculative `__cm_X__toString` rewrite
/// requires `arg 0: ClassRef("X")` and rejects the primitive receiver
/// at the checker's arg-admit gate. Demoting sends the call back
/// through the primitive method surface (`Number.prototype.toString`,
/// `String.prototype.toString`, `Boolean.prototype.toString`) which
/// the interception arms in `ssa_lower_call_universal_methods` are
/// already wired for. A host namespace object (`process`,
/// `process.stdout`) is no instance of any class either: a class of the
/// program owning `cwd` or `write` must not take `process.cwd()`.
pub(super) fn is_builtin_container_ty(t: &Type) -> bool {
    matches!(
        t,
        Type::Object(_)
            | Type::Map(..)
            | Type::Set
            | Type::WeakMap
            | Type::WeakSet
            | Type::Array(_)
            | Type::String
            | Type::Promise(_)
            | Type::MapIter(..)
            | Type::ArrIter
            | Type::RegExp
            | Type::Date
            | Type::Number
            | Type::Boolean
            | Type::BigInt
    )
}

/// Whether the receiver `recv` asserts a type on an `any` value
/// (`(a as P).get()`, `(a as P)!.get()`). The assertion converts
/// nothing, so the value is whatever the `any` held, an instance of no
/// class or of another one included, and the call reads the value's
/// own member by name, as it does on the `any` itself. `expr_types` has
/// the receiver typed.
pub(crate) fn asserts_out_of_any(
    ast: &Ast,
    expr_types: &std::collections::HashMap<ExprId, Type>,
    mut recv: ExprId,
) -> bool {
    while let Expr::As { expr, ty_ann } = ast.get_expr(recv)
        && ty_ann == "__nonnull__"
    {
        recv = *expr;
    }
    matches!(ast.get_expr(recv), Expr::As { expr, ty_ann }
        if ty_ann != "__nonnull__" && matches!(expr_types.get(expr), Some(Type::Any)))
}
