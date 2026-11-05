//! A typed store into a struct or class cell: the slot takes a typed
//! value; a number slot handed an any-lane value or a `null` joins the
//! any lane, which a store through a class instance keys by its class
//! (`super::super::shadow_names::classed`).

use std::collections::HashMap;

use super::{Hit, Kind, may_hold_unspelled};
use crate::ast::{Ast, ExprId};
use crate::check::Type;

/// What the typed store of `value` into the field `name` of `obj` reaches.
pub(super) fn hit(
    ast: &Ast,
    expr_types: &HashMap<ExprId, Type>,
    (obj, name): (ExprId, &str),
    value: Option<ExprId>,
) -> Hit {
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
    while let Some(Type::Nullable(inner)) = t {
        t = Some(inner);
    }
    match t {
        Some(Type::Struct(fs)) => fs.iter().find(|(k, _)| *k == name).is_none_or(|(_, t)| {
            matches!(t, Type::Number) || matches!(t, Type::Nullable(n) if **n == Type::Number)
        }),
        _ => crate::ast_throw_info::class_field_ann(ast, expr_types, obj, name)
            .is_none_or(|a| a == "number" || a == crate::ssa_lower_parse_type::OPTIONAL_NUMBER_ANN),
    }
}
