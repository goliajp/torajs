//! An object value that fits a struct slot by layout while holding
//! `any` where the slot types the field: `h: { b: any }` into a
//! `{ b: { k: number } }` slot. `any` fits every field type, so the
//! lattice admits it, but the slot's face reads the field at the typed
//! layout: the NaN-boxed bits of the `any` value taken as a struct
//! pointer (a wild read for a number or `undefined`, an out-of-bounds
//! read or write for a smaller object). A slot without another route
//! for such a value refuses it while the `any` comes from a source
//! written in the body being checked ([`shown`]); one known from types
//! alone is admitted as before.

use std::collections::HashMap;

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, GenericAliasMap, Type};

/// The grep-able tag every such refusal starts with.
pub(crate) const TAG: &str = "layout-escape";

/// The reason every such refusal gives.
pub(crate) const WHY: &str = "a field the slot types holds an `any` value, \
                              which cannot be read at the slot's layout";

/// The refusal of a value hiding `any` at the slot position `at`
/// (`return`, `binding`, `argument 0`, ...). A temporary refusal until
/// the layout question is settled.
pub(crate) fn refusal(at: &str) -> String {
    format!("{TAG}: {at}: {WHY}")
}

/// The position at which `value`, typed `from`, carries an object
/// hiding a written `any` into the slot `to`: `at` when the value
/// itself does,
/// the literal's own position when a member of a fresh object or array
/// literal does (a fresh literal stores each member into the slot's
/// layout, so a member that is itself `any` is stored, not hidden).
/// `None` when nothing does, or a member's type is not known here.
pub(crate) fn escape_at(
    checker: &Checker,
    ast: &Ast,
    to: &Type,
    (value, from): (ExprId, &Type),
    at: &'static str,
) -> Option<&'static str> {
    let members: Vec<(&Type, ExprId, &'static str)> =
        match (strip_optional(to), ast.get_expr(value)) {
            (Type::Struct(tf), Expr::ObjectLit { fields }) => fields
                .iter()
                .filter_map(|(k, v)| {
                    let (_, tt) = tf.iter().find(|(n, _)| n == k)?;
                    Some((tt, *v, "object literal field"))
                })
                .collect(),
            (Type::Array(te), Expr::Array(els)) => els
                .iter()
                .filter(|e| !matches!(ast.get_expr(**e), Expr::Spread { .. }))
                .map(|e| (&**te, *e, "array element"))
                .collect(),
            _ => return hides_shown_any(checker, ast, to, (value, from)).then_some(at),
        };
    members.into_iter().find_map(|(tt, v, at)| {
        let vt = checker.expr_types.get(&v)?;
        escape_at(checker, ast, tt, (v, vt), at)
    })
}

/// The refusal of a store of `value` into a field typed `field_ty`: a
/// class field's initializer, or any other field write.
pub(crate) fn field_store(
    checker: &Checker,
    ast: &Ast,
    field_ty: &Type,
    value: (ExprId, &Type),
) -> Result<(), String> {
    let at = match (ast.class_field_init_roots).binary_search_by_key(&value.0.0, |r| r.0) {
        Ok(_) => "class field",
        Err(_) => "field write",
    };
    match escape_at(checker, ast, field_ty, value, at) {
        Some(at) => Err(refusal(at)),
        None => Ok(()),
    }
}

/// [`hides_typed_any`], with the `any` written in the body being
/// checked ([`shown::shown`]).
pub(crate) fn hides_shown_any(
    checker: &Checker,
    ast: &Ast,
    to: &Type,
    value: (ExprId, &Type),
) -> bool {
    hides_typed_any(checker, to, value.1) && shown::shown(checker, ast, strip_optional(to), value)
}

/// The struct an optional or `| undefined` slot holds when set.
pub(crate) fn strip_optional(t: &Type) -> &Type {
    match t {
        Type::Nullable(inner, _) if matches!(**inner, Type::Struct(_)) => inner,
        t => t,
    }
}

/// Does the struct `from` fit the struct slot `to` by layout while
/// holding `any` where `to` types the field, at any depth?
pub(crate) fn hides_typed_any(checker: &Checker, to: &Type, from: &Type) -> bool {
    let tables = (
        &*checker.class_structs,
        &*checker.aliases,
        &checker.generic_alias_decls,
    );
    hides_typed_any_in(tables, to, from)
}

/// The class layouts, the type aliases and the generic declarations a
/// slot's type resolves through.
pub(crate) type Tables<'a> = (
    &'a HashMap<String, Type>,
    &'a HashMap<String, Type>,
    &'a GenericAliasMap,
);

/// [`hides_typed_any`] over the type tables `t`.
pub(crate) fn hides_typed_any_in(t: Tables<'_>, to: &Type, from: &Type) -> bool {
    let to = strip_optional(to);
    matches!((to, from), (Type::Struct(_), Type::Struct(_)))
        && super::is_assignable_to_resolved(to, from, t.0, t.1, t.2)
        && hides_any(to, from)
}

/// Whether the struct `from` holds `any` in a field at any depth, which
/// [`hides_typed_any`] asks of every value it refuses: an object type
/// without one fits a struct slot only at a layout it can be read at.
pub(crate) fn holds_any_field(from: &Type) -> bool {
    match from {
        Type::Struct(ff) => ff
            .iter()
            .any(|(_, t)| *t == Type::Any || holds_any_field(t)),
        _ => false,
    }
}

fn hides_any(to: &Type, from: &Type) -> bool {
    match (to, from) {
        (Type::Any, _) => false,
        // a class slot reads what it is handed by the cell's class tag,
        // whichever class it was made from (the class crossings), so an
        // `any` there is no wild read
        (Type::ClassRef(_), Type::Any) => false,
        (_, Type::Any) => true,
        (Type::Nullable(t, _), f) => hides_any(t, f),
        (Type::Struct(tf), Type::Struct(ff)) => tf.iter().any(|(n, tt)| {
            ff.iter()
                .find(|(m, _)| m == n)
                .is_some_and(|(_, ft)| hides_any(tt, ft))
        }),
        _ => false,
    }
}

mod shown;
#[cfg(test)]
mod tests;
