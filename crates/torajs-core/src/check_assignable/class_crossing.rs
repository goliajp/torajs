//! An instance of one class admitted where another class's instance is
//! expected (`const n: N = new P()`, with neither extending the other).
//!
//! Class types are structural: `P` fits `N` when it has every member
//! `N` declares. The field half is the struct rule; the method half is
//! checked here, since a class keeps its methods out of the instance
//! layout the struct rule compares — a `P` without `N`'s `m` is refused
//! the way a missing field is.
//! Every admitted crossing is noted, so that a call of `m` through an
//! `N`-typed receiver can tell the classes whose instances may stand
//! behind it, each of which runs its own `m`. The notes gather over one
//! check round, like the interface witness flows beside them, and the
//! round that lowers settles them into `Ast::class_crossings`.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::check::Type;

mod any_field;
mod demote;
mod elem;
mod note;
mod report;
mod sigs;
mod slot_bodies;
mod struct_shape;
mod table;
pub(crate) use any_field::{any_field_stores, note_any_field, note_any_object};
pub(crate) use demote::{alt_method, held, misses_body, noted, noted_size, stale};
pub(crate) use elem::{class_pair, written_param};
pub(crate) use note::{
    behind_object, declared, declared_leaf, in_slot, note, note_anywhere, note_cast, object_leaf,
    quiet, reorders_both_ways, union_fits, within_slot, written_inner,
};
#[cfg(any(debug_assertions, test))]
pub(crate) use report::place;
pub(crate) use report::typing;
pub(crate) use slot_bodies::slot_bodies;
pub(crate) use struct_shape::{
    Crossed, StructCrossings, apart, between, literal_scope, note_struct_field, struct_any_names,
};
pub(crate) use table::install;

/// The members each class declares itself, and the class tree.
#[derive(PartialEq, Debug, Default)]
pub struct Table {
    /// methods, accessors, and the method under `[Symbol.iterator]`
    /// (spelled `__sym_Symbol_iterator__`; every other symbol key is
    /// installed at run time, under no name a check can compare)
    members: HashMap<String, HashSet<String>>,
    /// the methods among them a call can name
    methods: HashMap<String, HashSet<String>>,
    /// members declared `private` or `protected`, by declaring class
    hidden: HashMap<String, HashSet<String>>,
    parents: HashMap<String, Option<String>>,
    /// classes below a builtin (`extends Error`), whose inherited
    /// members this table does not list
    builtin_below: HashSet<String>,
    /// the signature of each method a call can name, by class
    sigs: sigs::Sigs,
}

#[derive(Debug, Default, Clone)]
struct Notes {
    /// target class → the classes whose instances were admitted there
    crossings: BTreeMap<String, BTreeSet<String>>,
    /// (target, source, member, separate): a refusal for a member the
    /// source lacks, or (`separate`) declares apart from the target's
    /// private or protected one
    missing: BTreeSet<(String, String, String, bool)>,
    /// field-name sequence → the fields its receivers read by name
    /// (`struct_shape`)
    structs: StructCrossings,
    /// what noted each of the above, kept for `TORAJS_CROSSING_REPORT`
    sites: report::Sites,
    /// the object literals whose own sequence went unnoted, as built in
    /// their slot's layout (`lit_pin`)
    exempt: crate::check_assignable::lit_pin::Exempt,
}

thread_local! {
    static TABLE: RefCell<Rc<Table>> = RefCell::new(Rc::default());
    static NOTES: RefCell<Notes> = RefCell::new(Notes::default());
}

/// The members every object inherits from `Object.prototype`.
const OBJECT_PROTO: [&str; 7] = [
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
];

fn chain<'a>(
    parents: &'a HashMap<String, Option<String>>,
    c: &'a str,
) -> impl Iterator<Item = &'a str> + 'a {
    std::iter::successors(Some(c), move |c| parents.get(*c)?.as_deref()).take(parents.len() + 1)
}

pub(crate) fn begin_round() {
    NOTES.with(|n| *n.borrow_mut() = Notes::default());
}

/// What the round has noted so far: the crossings, and what may stand
/// behind a class type besides them (`class_open`).
type Mark = (Notes, super::class_open::Flags);

fn mark() -> Mark {
    (
        NOTES.with(|n| n.borrow().clone()),
        super::class_open::flags(),
    )
}

/// Put `mark` back as what the round has noted, answering what it
/// replaces.
fn put(mark: Mark) -> Mark {
    (
        NOTES.with(|n| n.replace(mark.0)),
        super::class_open::replace(mark.1),
    )
}

/// The class a placeholder names, without its type arguments.
fn class_of(t: &Type) -> Option<&str> {
    let Type::ClassRef(c) = t else { return None };
    let c = c.split('<').next().unwrap_or(c);
    Some(c.split("$$").next().unwrap_or(c))
}

/// Whether the placeholder `t` names a declared class: an interface,
/// a generic alias closing its cycle, or a builtin is none.
pub(crate) fn names_class(t: &Type) -> bool {
    class_of(t).is_some_and(|c| TABLE.with(|tb| tb.borrow().parents.contains_key(c)))
}

/// The two classes of a pairing that crosses between unrelated (or
/// upward-related) classes: `from` is not `to` nor below it.
fn crossing<'a>(table: &Table, to: &'a str, from: &'a str) -> Option<(&'a str, &'a str)> {
    if !table.parents.contains_key(to) || !table.parents.contains_key(from) {
        return None;
    }
    (!chain(&table.parents, from).any(|a| a == to)).then_some((to, from))
}

/// `Some(false)` when `from`, an instance of another class, lacks a
/// method `to` declares (noted for the diagnostic); `None` leaves the
/// pairing to the structural rules. Arrays and nullables are peeled
/// pairwise first. A field of the method's name (`m = () => …`) in
/// `from`'s layout (`class_structs`) is the member.
#[inline]
pub(crate) fn methods_fit(
    to: &Type,
    from: &Type,
    class_structs: &HashMap<String, Type>,
) -> Option<bool> {
    if !class_leaf(to) || !class_leaf(from) {
        return None;
    }
    pair_methods_fit(to, from, class_structs)
}

/// Whether `t` is a class type under arrays and nullables: every other
/// pairing (the overwhelming share the assignability rules ask about)
/// leaves the class tests below on this one look.
#[inline]
fn class_leaf(mut t: &Type) -> bool {
    loop {
        match t {
            Type::Array(i) | Type::Nullable(i, _) => t = i,
            Type::ClassRef(_) => return true,
            _ => return false,
        }
    }
}

fn pair_methods_fit(to: &Type, from: &Type, class_structs: &HashMap<String, Type>) -> Option<bool> {
    match (to, from) {
        (Type::Array(t), Type::Array(f)) | (Type::Nullable(t, _), Type::Nullable(f, _)) => {
            return methods_fit(t, f, class_structs);
        }
        (Type::Nullable(t, _), f) => return methods_fit(t, f, class_structs),
        _ => {}
    }
    if class_of(to)? == class_of(from)? {
        return None;
    }
    let table = TABLE.with(|t| t.borrow().clone());
    let (to, from) = crossing(&table, class_of(to)?, class_of(from)?)?;
    if table.builtin_below.contains(from) {
        return None;
    }
    let field = |m: &str| match class_structs.get(from) {
        Some(Type::Struct(fs)) => fs.iter().any(|(k, _)| k == m),
        _ => false,
    };
    let has = |m: &str| {
        OBJECT_PROTO.contains(&m)
            || chain(&table.parents, from)
                .any(|c| table.members.get(c).is_some_and(|ms| ms.contains(m)))
            || field(m)
    };
    let mut wanted: Vec<&String> = chain(&table.parents, to)
        .filter_map(|c| table.members.get(c))
        .flatten()
        .collect();
    wanted.sort();
    let refused = match wanted.into_iter().find(|m| !has(m)) {
        Some(m) => (m.clone(), false),
        None => (separate_hidden(&table, (to, from), class_structs)?, true),
    };
    NOTES.with(|n| {
        let note = (to.to_string(), from.to_string(), refused.0, refused.1);
        n.borrow_mut().missing.insert(note);
    });
    Some(false)
}

/// A member declared `private` or `protected` in one of the two chains
/// and not by a class both share, which the other class has too (the
/// target always has its own): a class type is nominal in such a member.
fn separate_hidden(
    table: &Table,
    (to, from): (&str, &str),
    class_structs: &HashMap<String, Type>,
) -> Option<String> {
    let in_chain = |of: &str, c: &str| chain(&table.parents, of).any(|a| a == c);
    let to_has = |k: &str| {
        let declares = |c: &str| table.members.get(c).is_some_and(|ms| ms.contains(k));
        let field = |fs: &[(crate::ast::PropKey, Type)]| fs.iter().any(|(f, _)| f == k);
        chain(&table.parents, to).any(declares)
            || matches!(class_structs.get(to), Some(Type::Struct(fs)) if field(fs))
    };
    let mut found: Vec<&String> = (table.hidden.iter())
        .filter(|(c, _)| in_chain(to, c) != in_chain(from, c))
        .flat_map(|(c, ks)| ks.iter().filter(move |k| in_chain(to, c) || to_has(k)))
        .collect();
    found.sort();
    found.first().map(|k| k.to_string())
}

/// The lines naming each method whose absence refused a crossing.
pub(crate) fn missing_lines() -> Vec<String> {
    NOTES.with(|n| {
        (n.borrow().missing.iter())
            .map(|(to, from, m, separate)| {
                let m = shown(m);
                if *separate {
                    format!(
                        "type error: class `{from}` is not assignable to class `{to}`: they have separate declarations of a private or protected property `{m}`"
                    )
                } else {
                    format!(
                        "type error: property `{m}` is missing in class `{from}` but required in class `{to}`"
                    )
                }
            })
            .collect()
    })
}

/// A member as the program spells it: `[Symbol.iterator]` for the
/// method under that well-known symbol.
fn shown(m: &str) -> String {
    match m.strip_prefix("__sym_").and_then(|r| r.strip_suffix("__")) {
        Some(chain) => format!("[{}]", chain.replace('_', ".")),
        None => m.to_string(),
    }
}

/// Hand the round's crossings, and whether a class type is open past
/// them, to the AST the lowering reads.
pub(crate) fn settle(ast: &mut crate::ast::Ast) {
    ast.class_crossings = NOTES.with(|n| n.borrow().crossings.clone());
    ast.class_open = super::class_open::size().0;
    ast.struct_crossings = NOTES.with(|n| n.borrow().structs.clone());
    ast.lit_pins = NOTES.with(|n| n.borrow().exempt.clone());
    if report::on() {
        NOTES
            .with(|n| report::lines(ast, &n.borrow()))
            .iter()
            .for_each(|l| eprintln!("{l}"));
    }
}

#[cfg(test)]
mod tests;
