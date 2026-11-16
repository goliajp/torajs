//! The pairings the deep layer goes on with below a nullable, an array
//! and an object type, where a class may take an object holding its
//! fields in another order.

use super::{class_crossing, names_lead, struct_fields_fit};
use crate::check::{GenericAliasMap, Type};

pub(super) type Tables<'a> = (
    &'a std::collections::HashMap<String, Type>,
    &'a std::collections::HashMap<String, Type>,
    &'a GenericAliasMap,
);

/// The struct rule for two object types (each as written, and its
/// fields). A class takes an object holding its fields in another
/// order; the object is noted behind the class, whose fields it then
/// reads and writes by name. Through an array's element or an object's
/// field the object's own type reads the slot too, so the pairing is
/// admitted only where the reverse crossing lets that type read a
/// stored instance of the class by name as well.
pub(super) fn objects_fit(
    (to, to_fields): (&Type, &[(crate::ast::PropKey, Type)]),
    (from, from_fields): (&Type, &[(crate::ast::PropKey, Type)]),
    (class_structs, aliases, generic_aliases): Tables<'_>,
    seen: &mut std::collections::HashSet<(String, String)>,
) -> bool {
    let anywhere = !names_lead(to_fields, from_fields) && class_crossing::declared(to);
    if anywhere && class_crossing::in_slot() && !class_crossing::reorders_both_ways(to, from) {
        return false;
    }
    let fits = class_crossing::between((to, from), (to_fields, from_fields), || {
        let tables = (class_structs, aliases, generic_aliases);
        struct_fields_fit((to_fields, from_fields, anywhere), tables, seen)
    });
    if fits && anywhere {
        class_crossing::note_anywhere(to, from, class_structs);
    }
    fits
}

/// The members of the union `to_r` a value of an object type (`from`,
/// `from_r` resolved) is asked against one at a time, when one of them
/// is a class: the member that takes it may note a crossing.
pub(super) fn class_union<'a>(
    to_r: &'a Type,
    (from, from_r): (&Type, &Type),
) -> Option<&'a [Type]> {
    match to_r {
        Type::Union(ms)
            if !matches!(from_r, Type::Nullable(..))
                && class_crossing::object_leaf(from)
                && ms.iter().any(class_crossing::declared_leaf) =>
        {
            Some(ms)
        }
        _ => None,
    }
}

/// The pairing `T | undefined` (`to` as written, `inner` resolved)
/// compares for `from` (`from_r` resolved): `U | undefined` fits when
/// `U` fits `T`, for the pairs whose wrapped value the slot reads as
/// its own. A pairing that holds a class's fields in another order
/// goes on with the class as the program wrote it, which the struct
/// rule asks for; every other one with the resolved types.
pub(super) fn nullable_inners<'a>(
    (to, inner): (&'a Type, &'a Type),
    (from, from_r): (&'a Type, &'a Type),
) -> (&'a Type, &'a Type) {
    let (from_inner, unwrapped) = match from_r {
        Type::Nullable(f, _)
            if nullable_inners_fit(class_crossing::written_inner(to, inner), inner, f) =>
        {
            (f.as_ref(), true)
        }
        f => (f, false),
    };
    if !reordered(inner, from_inner) {
        return (inner, from_inner);
    }
    let from_inner = match unwrapped {
        true => class_crossing::written_inner(from, from_inner),
        false if class_crossing::declared(from) => from,
        false => from_inner,
    };
    (class_crossing::written_inner(to, inner), from_inner)
}

/// The element pairing of two arrays (each as written, and its resolved
/// element), as [`nullable_inners`] picks it.
pub(super) fn elements<'a>(
    (to, to_el): (&'a Type, &'a Type),
    (from, from_el): (&'a Type, &'a Type),
) -> (&'a Type, &'a Type) {
    match reordered(to_el, from_el) {
        true => (
            class_crossing::written_inner(to, to_el),
            class_crossing::written_inner(from, from_el),
        ),
        false => (to_el, from_el),
    }
}

/// Whether `from` holds the fields of the object type `to` in another
/// order, under arrays and nullables peeled pairwise.
fn reordered(to: &Type, from: &Type) -> bool {
    match (to, from) {
        (Type::Array(t), Type::Array(f)) | (Type::Nullable(t, _), Type::Nullable(f, _)) => {
            reordered(t, f)
        }
        (Type::Nullable(t, _), f) => reordered(t, f),
        (Type::Struct(t), Type::Struct(f)) => !names_lead(t, f),
        _ => false,
    }
}

/// May `from | undefined` be admitted to `to | undefined` as `from` is
/// to `to`? Only where the value keeps its own layout in the slot: a
/// function (its face is the census's to settle), an array into
/// `any[]`, and an object whose leading fields are the slot's own,
/// type for type (a subclass instance into its base), or, for a slot
/// of a class type (`written`), holds them in another order, read by
/// name. An object whose field the slot types otherwise does not: a
/// store through the slot would write that field in a layout the value
/// does not have.
fn nullable_inners_fit(written: &Type, to: &Type, from: &Type) -> bool {
    if let (Type::Struct(tf), Type::Struct(ff)) = (to, from)
        && !ff.starts_with(tf)
    {
        let same = |(n, t): &(crate::ast::PropKey, Type)| ff.iter().any(|(k, f)| k == n && f == t);
        return !names_lead(tf, ff) && tf.iter().all(same) && class_crossing::declared(written);
    }
    match (to, from) {
        (Type::Function(..), Type::Function(..)) => {
            crate::check_type_of_call_callback_subtype::void_widen::note(to, from);
            true
        }
        (Type::Array(el), Type::Array(_)) => matches!(**el, Type::Any),
        (Type::Struct(tf), Type::Struct(ff)) => ff.starts_with(tf),
        _ => false,
    }
}
