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
//! no interface declares, is not told apart as one, unless the class
//! took it holding the class's fields in another order: it is noted
//! then under `{}`, an object of no known layout.
//!
//! A pairing reached through an array's element or an object's field
//! is an alias: the container stays reachable under its own type, and
//! a store through the target's type (`ns.push(new N())` into a `P[]`
//! seen as `N[]`) leaves an instance of the target where the source's
//! type is read. Such a pairing of two classes is noted both ways.

use std::cell::Cell;
use std::collections::HashMap;

use super::report::Noted;
use super::{NOTES, TABLE, class_leaf, class_of, crossing, mark, put};
use crate::check::Type;
use crate::check_assignable::class_open::slot;

/// Note an admitted pairing that lets an instance of one class stand
/// where another's is expected, directly or through a value of a named
/// object type (every class filling its rows, and an object of no
/// class); arrays and nullables are peeled pairwise first, and two
/// function types slot by slot.
#[inline]
pub(crate) fn note(to: &Type, from: &Type, class_structs: &HashMap<String, Type>) {
    let functions = matches!((to, from), (Type::Function(..), Type::Function(..)));
    if functions || (class_leaf(to) && object_leaf(from)) {
        note_pair(to, from, (class_structs, Lay::Leading, in_slot()));
    }
}

/// [`note`] for a cast `from as to`, which compares no layout.
#[inline]
pub(crate) fn note_cast(to: &Type, from: &Type, class_structs: &HashMap<String, Type>) {
    if class_leaf(to) && object_leaf(from) {
        note_pair(to, from, (class_structs, Lay::Unknown, in_slot()));
    }
    crate::check_assignable::class_open::note_open(to, from, Some(class_structs));
}

thread_local! {
    static SLOT: Cell<bool> = const { Cell::new(false) };
}

/// Run `f`, a comparison of an array's elements, a map's values or an
/// object's fields against the slot type `to`, with the pairings it
/// notes taken as aliases. A comparison into a slot of a primitive type
/// notes nothing, and runs as it is.
pub(crate) fn within_slot<R>(to: &Type, f: impl FnOnce() -> R) -> R {
    if primitive(to) {
        return f();
    }
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            SLOT.with(|s| s.set(self.0));
        }
    }
    let _outer = Restore(SLOT.with(|s| s.replace(true)));
    f()
}

/// Whether a value compared into a slot of type `t` reaches no class
/// pairing.
fn primitive(t: &Type) -> bool {
    matches!(
        t,
        Type::Number
            | Type::String
            | Type::Boolean
            | Type::BigInt
            | Type::Literal(_)
            | Type::Null
            | Type::Undefined
            | Type::Void
            | Type::Never
            | Type::Any
    )
}

/// Whether some member of a union takes a value, each member asked by
/// `fits`. A member that takes it without noting a crossing is the one
/// the value is (`N | P` holding a `P`), and the members tried before
/// it note nothing; else the first member that takes it keeps its
/// notes. When none does, every member's notes stay, for the refusal.
pub(crate) fn union_fits<'t>(
    members: impl IntoIterator<Item = &'t Type>,
    mut fits: impl FnMut(&Type) -> bool,
) -> bool {
    let before = mark();
    let (mut taken, mut refused) = (None, before.clone());
    for m in members {
        let ok = fits(m);
        let after = put(before.clone());
        if !ok {
            refused.0.crossings.extend(after.0.crossings);
            refused.0.missing.extend(after.0.missing);
            super::report::keep_class_sites(&mut refused.0.sites, after.0.sites);
            refused.1 = refused.1.or(after.1);
        } else if after.0.crossings == before.0.crossings {
            put(after);
            return true;
        } else if taken.is_none() {
            taken = Some(after);
        }
    }
    let fit = taken.is_some();
    put(taken.unwrap_or(refused));
    fit
}

/// Run `f`, a comparison that only asks whether a value would fit and
/// admits nothing (a binding narrowed to the members its value fits),
/// with whatever it notes dropped.
pub(crate) fn quiet<R>(f: impl FnOnce() -> R) -> R {
    let before = mark();
    let r = f();
    put(before);
    r
}

/// Whether the pairing under comparison is an array's element or an
/// object's field.
pub(crate) fn in_slot() -> bool {
    SLOT.with(Cell::get)
}

/// [`note`] for an object admitted into the class type `to` holding
/// the class's fields in another order than the class lays them out.
pub(crate) fn note_anywhere(to: &Type, from: &Type, class_structs: &HashMap<String, Type>) {
    note_pair(to, from, (class_structs, Lay::Anywhere, in_slot()));
}

/// Whether `t` names a declared class.
pub(crate) fn declared(t: &Type) -> bool {
    class_of(t).is_some_and(|c| TABLE.with(|tb| tb.borrow().parents.contains_key(c)))
}

/// The inner type of `written`, one array or nullable layer as the
/// program wrote it, when that holds a declared class; else `resolved`,
/// the same inner type with the class read as its field struct.
pub(crate) fn written_inner<'a>(written: &'a Type, resolved: &'a Type) -> &'a Type {
    match written {
        Type::Nullable(w, _) | Type::Array(w) if declared_leaf(w) => w,
        _ => resolved,
    }
}

/// Whether `t` names a declared class under arrays and nullables.
pub(crate) fn declared_leaf(mut t: &Type) -> bool {
    while let Type::Array(i) | Type::Nullable(i, _) = t {
        t = i;
    }
    declared(t)
}

/// What an admission tells of where the object holds the class's
/// fields.
#[derive(Clone, Copy, PartialEq)]
enum Lay {
    /// first, in the class's order (the struct rule compared them)
    Leading,
    /// nothing (a cast)
    Unknown,
    /// in another order (the struct rule found them by name)
    Anywhere,
}

/// Whether `t` is a class or object type under arrays and nullables.
#[inline]
pub(crate) fn object_leaf(mut t: &Type) -> bool {
    loop {
        match t {
            Type::Array(i) | Type::Nullable(i, _) => t = i,
            Type::ClassRef(_) | Type::Struct(_) => return true,
            _ => return false,
        }
    }
}

/// The layouts, what the admission tells of the layout, and whether
/// the pairing is an alias (an element or a field).
type How<'a> = (&'a HashMap<String, Type>, Lay, bool);

fn note_pair(to: &Type, from: &Type, how: How<'_>) {
    match (to, from) {
        (Type::Array(t), Type::Array(f)) => return note_pair(t, f, (how.0, how.1, true)),
        (Type::Nullable(t, _), Type::Nullable(f, _)) => return note_pair(t, f, how),
        (Type::Nullable(t, _), f) => return note_pair(t, f, how),
        // a cast of a nullable value (`m.get(k) as N`) stands for the
        // value it holds when it is not null
        (t, Type::Nullable(f, _)) => return note_pair(t, f, how),
        (Type::Function(tps, tr), Type::Function(fps, fr)) => {
            return note_fn((tps, tr), (fps, fr), how);
        }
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
            Some(_) => {
                if how.2 && crossing(&table, f, to).is_some() {
                    note_crossing(f, [to.to_string()]);
                }
                vec![f.to_string()]
            }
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
    if !sources.is_empty() {
        super::sigs::note(&table, to, &sources);
        note_crossing(to, sources);
    }
}

pub(super) fn note_crossing(to: &str, sources: impl IntoIterator<Item = String>) {
    NOTES.with(|n| {
        let n = &mut *n.borrow_mut();
        let into = n.crossings.entry(to.to_string()).or_default();
        for from in sources {
            let noted = || Noted::Class(to.to_string(), from.clone());
            super::report::record(&mut n.sites, noted);
            into.insert(from);
        }
    });
}

/// Whether an alias may hold the class `to`'s fields in another order
/// than `from` does: `from` is a class too, and is noted both ways. An
/// object type keeps its fields where its own readers expect them.
pub(crate) fn reorders_both_ways(to: &Type, from: &Type) -> bool {
    declared(to) && declared(from)
}

/// A `from` called where a `to` is expected takes what `to`'s parameters
/// take, and gives back what its own return type holds.
fn note_fn((tps, tr): (&[Type], &Type), (fps, fr): (&[Type], &Type), how: How<'_>) {
    let n = tps.len().max(fps.len());
    let slots = (0..n).map_while(|i| Some((slot(tps, i)?, slot(fps, i)?)));
    slots.for_each(|(t, f)| note_pair(f, t, how));
    note_pair(tr, fr, how);
}

/// The name a value of the named object type `from` is noted under when
/// it may be an object of no class.
fn object_source(from: &Type, (class_structs, lay, _): How<'_>) -> Option<String> {
    let name = match from {
        Type::ClassRef(n) => n.clone(),
        Type::Struct(_) => {
            let name = crate::iface_witness::iface_name(from)
                .filter(|_| !class_structs.values().any(|s| s == from));
            match (name, lay) {
                (Some(name), _) => name,
                (None, Lay::Anywhere) => String::new(),
                (None, _) => return None,
            }
        }
        _ => return None,
    };
    let laid = if lay == Lay::Leading { "=" } else { "" };
    Some(format!("{{{name}{laid}}}"))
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
