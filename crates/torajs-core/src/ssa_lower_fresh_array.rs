//! Which expressions answer an array no other name holds, so a binding
//! may take or convert it without a later alias observing the change.

use std::collections::HashMap;

use crate::ast::{Ast, Expr, ExprId};

/// Array methods that answer an array no other name holds yet.
const FRESH_ARRAY_METHODS: [&str; 10] = [
    "map",
    "filter",
    "slice",
    "concat",
    "flat",
    "flatMap",
    "toSorted",
    "toReversed",
    "toSpliced",
    "with",
];

/// The built-in calls besides a [`FRESH_ARRAY_METHODS`] call on an
/// array that [`fresh_array`] counts.
#[derive(Clone, Copy)]
pub(crate) enum FreshVia {
    /// `s.split(sep)` on a string.
    Split,
    /// `Array.from` / `Array.of` on the global `Array`.
    ArrayCtor,
}

/// Does `e` answer an array nothing else holds: an array literal, or
/// what a built-in that allocates its result returns (a
/// [`FRESH_ARRAY_METHODS`] call on an array, or the calls `via` names)?
/// A call to anything else may hand out an array it keeps.
pub(crate) fn fresh_array(
    ast: &Ast,
    types: &HashMap<ExprId, crate::check::Type>,
    e: ExprId,
    via: FreshVia,
) -> bool {
    use crate::check::Type as T;
    match ast.get_expr(e) {
        Expr::Array(_) => true,
        Expr::Call { callee, .. } => match ast.get_expr(*callee) {
            Expr::Member { obj, name } => match (types.get(obj), via) {
                (Some(T::Array(_)), _) => FRESH_ARRAY_METHODS.contains(&name.as_str()),
                (Some(T::String), FreshVia::Split) => name == "split",
                // the checker types `Array` so only while it names the
                // global constructor, not a binding shadowing it
                (Some(T::Object("Array")), FreshVia::ArrayCtor) => {
                    matches!(name.as_str(), "from" | "of")
                }
                _ => false,
            },
            _ => false,
        },
        Expr::As { expr, .. } | Expr::Sequence { right: expr, .. } => {
            fresh_array(ast, types, *expr, via)
        }
        _ => false,
    }
}
