//! Built-in methods a member read reaches through the prototype chain
//! rather than as an own property of what it names: `Int32Array.from`
//! (inherited from %TypedArray%, §23.2.6), `({}).toString` (from
//! Object.prototype) and `Object.hasOwnProperty` (a constructor is a
//! function, so Function.prototype and then Object.prototype answer).
//!
//! The checker types such a read as a Function, but the lowering reads
//! it as a runtime any cell, so `.call` / `.apply` / `.bind` on it can
//! only re-bind the thisArg in the runtime dispatcher (§20.2.3.3).
//! The checker (`route_fn_value`) and the any-method lane's admission
//! both ask these questions, each with its own view of the types.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::Type;

/// The methods of Object.prototype (§20.1.3) a plain object inherits.
fn is_object_proto_method(m: &str) -> bool {
    matches!(
        m,
        "hasOwnProperty"
            | "isPrototypeOf"
            | "propertyIsEnumerable"
            | "toString"
            | "toLocaleString"
            | "valueOf"
    )
}

/// The methods of Function.prototype (§20.2.3) every constructor inherits.
fn is_function_proto_method(m: &str) -> bool {
    matches!(m, "apply" | "bind" | "call" | "toString")
}

/// `obj` read as `ns.m` off a built-in constructor's name, where `m`
/// is inherited rather than one of its own statics: the name read (for
/// the caller to check that no program binding owns it) and `ns`.
pub(crate) fn ctor_read(ast: &Ast, obj: ExprId) -> Option<(ExprId, &str)> {
    let Expr::Member { obj: base, name: m } = ast.get_expr(obj) else {
        return None;
    };
    match ast.get_expr(*base) {
        Expr::Ident(n) if ctor_inherits(n, m) => Some((*base, n.as_str())),
        _ => None,
    }
}

/// `obj` read as `o.m` with `m` an Object.prototype method: the
/// receiver, for the caller to ask [`object_lacks`] of its type.
pub(crate) fn object_read(ast: &Ast, obj: ExprId) -> Option<(ExprId, &str)> {
    match ast.get_expr(obj) {
        Expr::Member { obj: base, name: m } if is_object_proto_method(m) => {
            Some((*base, m.as_str()))
        }
        _ => None,
    }
}

/// Whether a receiver typed `ty` inherits `m` instead of declaring it:
/// an object literal or a structurally typed object. Class instances
/// type as `ClassRef`, and arrays and strings have lanes of their own.
pub(crate) fn object_lacks(ty: Option<&Type>, m: &str) -> bool {
    matches!(ty, Some(Type::Struct(fields)) if !fields.iter().any(|(k, _)| k == m))
}

/// `ns.m` on a built-in constructor where `m` is not one of its own
/// statics: `from` / `of` on a concrete typed-array constructor, or a
/// Function.prototype / Object.prototype method.
fn ctor_inherits(ns: &str, m: &str) -> bool {
    if matches!(m, "from" | "of") {
        return crate::ssa_lower_call_typedarray::kind_of_name(ns).is_some();
    }
    crate::ssa_lower_member_builtin_namespace::proto_method_tag(ns).is_some()
        && torajs_rc::ns_static::ns_static_id(ns, m) < 0
        && (is_function_proto_method(m) || is_object_proto_method(m))
}
