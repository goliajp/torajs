//! A typed store into a struct or class cell: the slot takes a typed
//! value. A number slot handed an any-lane value or a `null`, and a
//! string or boolean slot handed an any-lane value of another kind, join
//! the any lane, which a store through a class instance keys by its
//! class (`super::super::shadow_names::classed`).

use std::collections::HashMap;

use super::super::shadow_names::SlotKind;
use super::{Hit, Kind, may_hold_unspelled, value_kind};
use crate::ast::type_ann::literal::Lit;
use crate::ast::{Ast, Expr, ExprId};
use crate::check::{GenericAliasMap, Type};

/// The checker's class shapes, which resolve a class instance's field
/// to the type its typed reads are checked against.
#[derive(Clone, Copy)]
pub struct ClassShapes<'a> {
    pub structs: &'a HashMap<String, Type>,
    pub aliases: &'a HashMap<String, Type>,
    pub generic_aliases: &'a GenericAliasMap,
}

/// What the typed store of `value` into the member `target` reaches. An
/// update through an assertion of a `string` or `boolean` field of a
/// class instance (`(this.s as any)++`) stores a number of any kind of
/// slot, keyed by the class (`check_type_of_post_incr::step_field`).
pub(super) fn hit(
    facts: &super::super::write_kind::Facts<'_, '_>,
    target: ExprId,
    value: Option<ExprId>,
) -> Hit {
    let (ast, expr_types) = (facts.ast, facts.expr_types);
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
    let Some(v) = value else {
        return Hit::None;
    };
    let reaches = match field_slot(ast, facts.classes, expr_types.get(&obj), name) {
        None | Some(SlotKind::Number) => may_hold_unspelled(expr_types.get(&v)),
        Some(slot @ (SlotKind::String | SlotKind::Boolean)) => {
            matches!(expr_types.get(&v), None | Some(Type::Any))
                && !value_fits(ast, expr_types, v, slot)
        }
        Some(SlotKind::Other | SlotKind::Accessor | SlotKind::Heap) => false,
    };
    if !reaches {
        return Hit::None;
    }
    let class = super::super::shadow_names::classed::key(ast, expr_types.get(&obj));
    match class {
        Some(c) => Hit::Field(c.to_string(), name.to_string()),
        None => Hit::Name(name.to_string(), Kind::Unknown),
    }
}

/// Whether the any-lane value `v` is known to be of the kind a `slot`
/// slot holds, which the any lane's [[Set]] stores into the slot.
pub(crate) fn value_fits(
    ast: &Ast,
    expr_types: &HashMap<ExprId, Type>,
    v: ExprId,
    slot: SlotKind,
) -> bool {
    matches!(
        (value_kind(ast, expr_types, v), slot),
        (Kind::Number, SlotKind::Number)
            | (Kind::String, SlotKind::String)
            | (Kind::Boolean, SlotKind::Boolean)
    )
}

/// The kind of the slot of the field `name` of a receiver of type
/// `recv`, read off the checked member type the way the checker's typed
/// read of it reads it (`check_type_of_member::mistyped_read`). `None`
/// when the field is not known, which counts as a slot of any kind: so
/// is a field a specialization of a generic class types as no scalar
/// (`Box<any>`'s `v: T`), since a value of that type may hold another
/// specialization's instance, whose slot its own type argument lays out.
fn field_slot(
    ast: &Ast,
    classes: ClassShapes<'_>,
    recv: Option<&Type>,
    name: &str,
) -> Option<SlotKind> {
    let mut t = recv?;
    while let Type::Nullable(inner, _) = t {
        t = inner;
    }
    let generic = matches!(t, Type::ClassRef(c) if c.contains(['<', '$'])
        || ast.class_type_params.get(c).is_some_and(|ps| !ps.is_empty()));
    let resolved = crate::check_resolve_class_ref::resolve_class_ref_cow(
        t,
        classes.structs,
        classes.aliases,
        classes.generic_aliases,
    );
    let Type::Struct(fs) = &*resolved else {
        return None;
    };
    let (_, ft) = fs.iter().find(|(k, _)| *k == name)?;
    match member_slot(ft) {
        SlotKind::Other if generic => None,
        slot => Some(slot),
    }
}

/// The slot kind of a member of the checked type `t`, an optional one
/// too. A union of literals of one kind takes that kind's slot.
fn member_slot(t: &Type) -> SlotKind {
    match t {
        Type::Nullable(t, _) => member_slot(t),
        Type::Union(ts) => {
            let kind = |t: &Type| match t {
                Type::Literal(Lit::Num(_) | Lit::Str(_) | Lit::Bool(_)) => SlotKind::of_member(t),
                _ => SlotKind::Other,
            };
            let first = ts.first().map_or(SlotKind::Other, kind);
            match ts.iter().all(|t| kind(t) == first) {
                true => first,
                false => SlotKind::Other,
            }
        }
        t => SlotKind::of_member(t),
    }
}

#[cfg(test)]
mod tests;
