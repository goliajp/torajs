//! An object value that fits a struct slot by layout while holding
//! `any` where the slot types the field: `h: { b: any }` into a
//! `{ b: { k: number } }` slot. `any` fits every field type, so the
//! lattice admits it, but the slot's face reads the field at the typed
//! layout: the NaN-boxed bits of the `any` value taken as a struct
//! pointer (a wild read for a number or `undefined`, an out-of-bounds
//! read or write for a smaller object). A slot without another route
//! for such a value refuses it.

use crate::check::{Checker, Type};

/// The refusal text, after the slot's own `expected …, got …` words.
pub(crate) const WHY: &str = "a field the slot types holds an `any` value, \
                              which cannot be read at the slot's layout";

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
    let to = strip_optional(to);
    matches!((to, from), (Type::Struct(_), Type::Struct(_)))
        && super::is_assignable_to_resolved(
            to,
            from,
            &checker.class_structs,
            &checker.aliases,
            &checker.generic_alias_decls,
        )
        && hides_any(to, from)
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

#[cfg(test)]
mod tests;
