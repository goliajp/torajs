//! A typed store into a struct or class cell: the slot takes a typed
//! value; a number slot handed an any-lane value or a `null` joins the
//! any lane, which a store through a class instance keys by its class
//! (`super::super::shadow_names::classed`).

use std::collections::HashMap;

use super::{Hit, Kind, may_hold_unspelled};
use crate::ast::{Ast, Expr, ExprId};
use crate::check::Type;

/// What the typed store of `value` into the member `target` reaches. An
/// update through an assertion of a `string` or `boolean` field of a
/// class instance (`(this.s as any)++`) stores a number of any kind of
/// slot, keyed by the class (`check_type_of_post_incr::step_field`).
pub(super) fn hit(
    ast: &Ast,
    expr_types: &HashMap<ExprId, Type>,
    target: ExprId,
    value: Option<ExprId>,
) -> Hit {
    let Expr::Member { obj, name } = ast.get_expr(target) else {
        return Hit::None;
    };
    let (obj, name) = (*obj, name.as_str());
    if value.is_none()
        && ast.asserted_targets.contains_key(&target)
        && let Some(c) = crate::check_type_of_post_incr::stepped_class(ast, expr_types, obj, name)
    {
        return Hit::Field(c.to_string(), name.to_string());
    }
    let unspelled = value.is_some_and(|v| may_hold_unspelled(expr_types.get(&v)));
    if !unspelled || !number_field(ast, expr_types, obj, name) {
        return Hit::None;
    }
    let class = super::super::shadow_names::classed::key(ast, expr_types.get(&obj));
    match class {
        Some(c) => Hit::Field(c.to_string(), name.to_string()),
        None => Hit::Name(name.to_string(), Kind::Unknown),
    }
}

/// Whether the field `name` of the struct-typed receiver `obj` is a
/// number slot: `number`, or an optional `number`. An unknown field
/// counts.
fn number_field(ast: &Ast, expr_types: &HashMap<ExprId, Type>, obj: ExprId, name: &str) -> bool {
    let mut t = expr_types.get(&obj);
    while let Some(Type::Nullable(inner, _)) = t {
        t = Some(inner);
    }
    match t {
        Some(Type::Struct(fs)) => fs.iter().find(|(k, _)| *k == name).is_none_or(|(_, t)| {
            matches!(t, Type::Number) || matches!(t, Type::Nullable(n, _) if **n == Type::Number)
        }),
        _ => crate::ast_throw_info::class_field_ann(ast, expr_types, obj, name)
            .is_none_or(|a| crate::check_type_ann::strip_nullish(&a) == "number"),
    }
}
