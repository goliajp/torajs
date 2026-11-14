//! A field of a class type admitting an `any` value.
//!
//! `const b: { h: H } = p` with `p: { h: any }` hands `b.h` whatever
//! `p.h` holds: an instance of another class with members of the same
//! names, an object of no class, any value at all. Nothing compares it
//! where it enters, and nothing copies it there (the two names are one
//! object). The field's readers are every receiver of `H`, so an object
//! of no known layout is noted behind the class (`{any}`, read like the
//! `{}` a cast of an object into it notes): a receiver of `H` then
//! reads and writes each field, and calls each method, by name on the
//! value it holds. Such a value may lack a field `H` declares, or hold
//! one of another type, so each field of `H` counts as written a value
//! of any kind by a store keyed by `H` ([`any_field_stores`]): a read
//! through a receiver that may hold what such a store wrote types
//! `any`, and answers what the value holds (`undefined` for a field it
//! lacks).

use std::collections::HashMap;

use super::note::{declared, note_crossing};
use super::{NOTES, class_of};
use crate::check::Type;

/// The source an `any` value admitted into a class-typed field is noted
/// under.
const ANY: &str = "{any}";

/// Note an object of no known layout behind `to`, the type of an
/// object type's field that took a value of type `from`, when `from`
/// is `any`: behind `to` when it is a class type (or one that admits
/// null or undefined beside it), else behind each class type a field of
/// it holds, at any depth of object types.
pub(crate) fn note_any_field(to: &Type, from: &Type) {
    if matches!(from, Type::Any) {
        behind(to);
    }
}

/// [`note_any_field`] for an `any` value admitted into the object type
/// `to` itself (`const b: { h: H } = v as any`): each class type a field
/// of it holds. A class type `to` is not one: an `any` value bound to
/// it is held as it is and read by name where it is bound.
pub(crate) fn note_any_object(to: &Type, from: &Type) {
    if let (Type::Struct(fs), Type::Any) = (to, from) {
        fs.iter().for_each(|(_, t)| behind(t));
    }
}

fn behind(to: &Type) {
    let mut t = to;
    while let Type::Nullable(i, _) = t {
        t = i;
    }
    match t {
        Type::Struct(fs) => fs.iter().for_each(|(_, t)| behind(t)),
        _ if declared(t) => {
            if let Some(c) = class_of(t) {
                note_crossing(c, [ANY.to_string()]);
            }
        }
        _ => {}
    }
}

/// Each (class, field) of the classes the round noted an `any` value
/// behind, as stores keyed by the class that may leave the field
/// holding a value of any kind; the fields are `structs`' (the class
/// structs) when it has the class.
pub(crate) fn any_field_stores(structs: &HashMap<String, Type>) -> Vec<(String, String)> {
    NOTES.with(|n| {
        let n = n.borrow();
        let classes = (n.crossings.iter()).filter(|(_, from)| from.contains(ANY));
        let fields = classes.filter_map(|(c, _)| match structs.get(c) {
            Some(Type::Struct(fs)) => Some(
                fs.iter()
                    .map(|(k, _)| (c.clone(), k.to_string_lossy_owned())),
            ),
            _ => None,
        });
        fields.flatten().collect()
    })
}
