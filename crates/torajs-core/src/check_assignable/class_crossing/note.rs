//! Noting what may stand behind a class type: an instance of another
//! class, or an object that is no class instance at all.
//!
//! A value of a named object type (an interface) admitted into a class
//! type `N` may be an instance of any class that fills the interface's
//! rows, or an object of no class, which carries its methods as its
//! own properties and is laid out as its own type is. Such an object is
//! noted under a source spelled `{I}`, which no class name can be, with
//! a trailing `=` when the admission compared the two layouts field by
//! field (the struct rule), so that `N`'s fields lead the object's own.
//! A cast compares nothing, so its object may lay the fields out in any
//! order. The checker reads a class type resolved to its field struct
//! too, so an object type that is some class's field struct, or that
//! no interface declares, is not told apart as one.

use std::collections::HashMap;

use super::{NOTES, TABLE, class_leaf, class_of, crossing};
use crate::check::Type;

/// Note an admitted pairing that lets an instance of one class stand
/// where another's is expected, directly or through a value of a named
/// object type (every class filling its rows, and an object of no
/// class); arrays and nullables are peeled pairwise first.
#[inline]
pub(crate) fn note(to: &Type, from: &Type, class_structs: &HashMap<String, Type>) {
    if class_leaf(to) && object_leaf(from) {
        note_pair(to, from, (class_structs, true));
    }
}

/// [`note`] for a cast `from as to`, which compares no layout.
#[inline]
pub(crate) fn note_cast(to: &Type, from: &Type, class_structs: &HashMap<String, Type>) {
    if class_leaf(to) && object_leaf(from) {
        note_pair(to, from, (class_structs, false));
    }
}

/// Whether `t` is a class or object type under arrays and nullables.
#[inline]
fn object_leaf(mut t: &Type) -> bool {
    loop {
        match t {
            Type::Array(i) | Type::Nullable(i) => t = i,
            Type::ClassRef(_) | Type::Struct(_) => return true,
            _ => return false,
        }
    }
}

fn note_pair(to: &Type, from: &Type, how: (&HashMap<String, Type>, bool)) {
    match (to, from) {
        (Type::Array(t), Type::Array(f)) | (Type::Nullable(t), Type::Nullable(f)) => {
            return note_pair(t, f, how);
        }
        (Type::Nullable(t), f) => return note_pair(t, f, how),
        // a cast of a nullable value (`m.get(k) as N`) stands for the
        // value it holds when it is not null
        (t, Type::Nullable(f)) => return note_pair(t, f, how),
        _ => {}
    }
    if !class_leaf(to) || !object_leaf(from) {
        return;
    }
    let Some(to) = class_of(to) else { return };
    if class_of(from) == Some(to) {
        return;
    }
    let table = TABLE.with(|t| t.borrow().clone());
    let sources = match class_of(from) {
        Some(f) if table.parents.contains_key(f) => match crossing(&table, to, f) {
            Some(_) => vec![f.to_string()],
            None => return,
        },
        _ if table.parents.contains_key(to) => {
            let classes = crate::iface_witness::classes_behind(from);
            let mut sources: Vec<String> = (classes.into_iter())
                .filter(|f| crossing(&table, to, f).is_some())
                .collect();
            sources.extend(object_source(from, how));
            sources
        }
        _ => return,
    };
    if sources.is_empty() {
        return;
    }
    NOTES.with(|n| {
        let mut n = n.borrow_mut();
        n.crossings
            .entry(to.to_string())
            .or_default()
            .extend(sources);
    });
}

/// The name a value of the named object type `from` is noted under when
/// it may be an object of no class.
fn object_source(
    from: &Type,
    (class_structs, laid): (&HashMap<String, Type>, bool),
) -> Option<String> {
    let name = match from {
        Type::ClassRef(n) => n.clone(),
        Type::Struct(_) => {
            let name = crate::iface_witness::iface_name(from)?;
            if class_structs.values().any(|s| s == from) {
                return None;
            }
            name
        }
        _ => return None,
    };
    Some(format!("{{{name}{}}}", if laid { "=" } else { "" }))
}

/// For a source noted behind a class: `None` when it is a class, else
/// the object type's name and whether the class's fields lead the
/// object's own.
pub(crate) fn behind_object(source: &str) -> Option<(&str, bool)> {
    let inner = source.strip_prefix('{')?.strip_suffix('}')?;
    Some(match inner.strip_suffix('=') {
        Some(n) => (n, true),
        None => (inner, false),
    })
}
