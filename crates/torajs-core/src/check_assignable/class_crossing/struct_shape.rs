//! An object type's field admitting a value laid out otherwise.
//!
//! A field the slot types `any` holds a boxed value where a field the
//! source types otherwise holds its own representation (a raw number,
//! a bare pointer to a cell of the field's layout), and the other way
//! round: `const q: { b: { k: number } } = h` with `h: { b: any }`
//! hands `q.b` whatever `h.b` holds, and `o: { n: any }` taking a
//! `{ n: number }` reads a raw integer as a boxed value. Nothing copies
//! the object where it enters (the two names are one object), and the
//! readers of a shared slot are every receiver of its type, so such an
//! admission is noted by field names: every receiver whose fields lead
//! a noted sequence reads and writes the noted field by name, on the
//! cell it holds. A nested object type the `any` side may stand for is
//! noted whole: whatever object the field holds, of any layout, is read
//! by name throughout. A class type keeps its own lane
//! (`any_field::note_any_field`).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use super::report::{self, Noted};
use super::{NOTES, Notes};
use crate::ast::{ExprId, PropKey};
use crate::check::Type;
use crate::check_assignable::lit_pin::{self, LitSite};

/// The field lists of the slot's object type and the value's, in that order.
type FieldPair<'a> = (&'a [(PropKey, Type)], &'a [(PropKey, Type)]);

/// Which fields of the cells noted under a field-name sequence are read
/// by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Crossed {
    /// Every field: the cell may be an object of any layout.
    All,
    /// These: the cell lays them out with another representation.
    Fields(BTreeSet<PropKey>),
}

/// Field-name sequence of an object type → the fields its receivers
/// read by name (`Ast::struct_crossings`).
pub type StructCrossings = BTreeMap<Vec<PropKey>, Crossed>;

thread_local! {
    /// Whether the object types under comparison are a declared
    /// class's (slot, value), and whether the value is the object
    /// literal [`literal_scope`] names.
    static PAIR: Cell<(bool, bool, bool)> = const { Cell::new((false, false, false)) };
    /// Inside [`literal_scope`] for an object literal: how many object
    /// comparisons enclose the current one (`None` outside, or for a
    /// value that is no literal).
    static LITERAL: Cell<Option<u32>> = const { Cell::new(None) };
    /// The object literal [`literal_scope`] names, and its type.
    static LITERAL_TY: RefCell<Option<(ExprId, Type)>> = const { RefCell::new(None) };
}

/// Run `f`, the comparison of the value `value` against the slot type
/// its position `site` stores it in, telling the notes below whether
/// the value is an object literal written where the lowering lays it
/// out in the slot's own layout (`lit_pin::pins`). Such a literal's fields
/// are cast or boxed into the slot's slots as it is built, so no cell
/// of its own layout reaches the slot's readers: its own comparison
/// (an outermost one in `f` of a value of the literal's type `ty`)
/// notes no sequence, while every object it holds is compared as any
/// other value is. A comparison no `between` encloses (a dictionary's
/// values, say) is of a type the literal holds, never its own.
pub(crate) fn literal_scope<R>(
    ast: &crate::ast::Ast,
    site: LitSite,
    (value, ty): (ExprId, &Type),
    f: impl FnOnce() -> R,
) -> R {
    let lit = lit_pin::pins(site) && crate::check_assignable::plain_object_literal(ast, value);
    let outer = LITERAL.with(|l| l.replace(lit.then_some(0)));
    let outer_ty = LITERAL_TY.with(|t| t.replace(lit.then(|| (value, ty.clone()))));
    let r = report::at(ast, value, f);
    LITERAL_TY.with(|t| *t.borrow_mut() = outer_ty);
    LITERAL.with(|l| l.set(outer));
    r
}

/// Run `f`, the typing of an expression, outside any [`literal_scope`]:
/// what it compares is its own values, never the literal.
#[inline]
pub(crate) fn apart<R>(f: impl FnOnce() -> R) -> R {
    let outer = LITERAL.with(|l| l.replace(None));
    let r = f();
    LITERAL.with(|l| l.set(outer));
    r
}

/// Run `f`, the field-by-field comparison of a value of `from` against
/// the slot type `to`, every comparison of the fields' own types
/// included, telling the notes below which of the two is a declared
/// class. A class slot is read through the class's own lane
/// (`class_crossing::note`, `any_field`), which notes what may stand
/// behind it; a class value is read by its tag wherever a receiver of
/// an object type reads it by name, so only the slot's sequence is
/// noted. The literal [`literal_scope`] names is taken as built in the
/// slot's layout only when each of its fields fits its slot as the
/// lowering stores it (`lit_pin::fields_pin`, over `fields`, the slot's
/// and the value's); otherwise it is laid out on its own, and noted.
pub(crate) fn between<R>(
    (to, from): (&Type, &Type),
    fields: FieldPair<'_>,
    f: impl FnOnce() -> R,
) -> R {
    let depth = LITERAL.with(Cell::get);
    let now = (
        super::note::declared(to),
        super::note::declared(from),
        depth == Some(0)
            && LITERAL_TY.with(|t| t.borrow().as_ref().is_some_and(|l| &l.1 == from))
            && lit_pin::fields_pin(fields.0, fields.1),
    );
    let outer = PAIR.with(|c| c.replace(now));
    LITERAL.with(|l| l.set(depth.map(|d| d + 1)));
    let r = f();
    LITERAL.with(|l| l.set(depth));
    PAIR.with(|c| c.set(outer));
    r
}

/// Note the field `name` of an object type laid out as `to_fields`
/// taking a value of type `from` (the field `name` of `from_fields`) into
/// a slot of type `to`, when one side is `any` and the other is not;
/// `resolve` reads a named type as its fields.
pub(crate) fn note_struct_field(
    (to_fields, from_fields): FieldPair<'_>,
    name: &PropKey,
    (to, from): (&Type, &Type),
    resolve: &dyn Fn(&Type) -> Type,
) {
    let (to_any, from_any) = (matches!(to, Type::Any), matches!(from, Type::Any));
    let (to_class, from_class, literal) = PAIR.with(Cell::get);
    if to_any == from_any || matches!(from, Type::Never) || to_class {
        return;
    }
    let mut typed = if to_any { from } else { to };
    while let Type::Nullable(t, _) = typed {
        typed = t;
    }
    NOTES.with(|n| {
        let s = &mut *n.borrow_mut();
        // a literal's `any` field value is cast into the slot's type as
        // the literal is built, and a cast keeps a cell of another
        // layout as it is only when the slot is read by name throughout
        if literal {
            if let Some(eid) = LITERAL_TY.with(|t| t.borrow().as_ref().map(|l| l.0)) {
                s.exempt.insert(eid);
            }
            if from_any {
                whole(s, typed, resolve, &mut Vec::new());
            }
            return;
        }
        let sides: &[&[(PropKey, Type)]] = match from_class {
            true => &[to_fields],
            false => &[to_fields, from_fields],
        };
        for fields in sides {
            let key: Vec<PropKey> = fields.iter().map(|(k, _)| k.clone()).collect();
            add(s, key, Some(name));
        }
        // a class-typed field's value is read through the class's own
        // lane, which notes an `any` value behind the class (`any_field`)
        whole(s, typed, resolve, &mut Vec::new());
    });
}

/// Note every object type `t` may hold, at any depth, whole.
fn whole(s: &mut Notes, t: &Type, resolve: &dyn Fn(&Type) -> Type, seen: &mut Vec<Vec<PropKey>>) {
    let fs = match t {
        Type::Nullable(i, _) | Type::Array(i) => return whole(s, i, resolve, seen),
        Type::ClassRef(_) if !super::note::declared(t) => {
            let r = resolve(t);
            if !matches!(r, Type::ClassRef(_)) {
                whole(s, &r, resolve, seen);
            }
            return;
        }
        Type::Struct(fs) => fs,
        _ => return,
    };
    let key: Vec<PropKey> = fs.iter().map(|(k, _)| k.clone()).collect();
    if seen.contains(&key) {
        return;
    }
    add(s, key.clone(), None);
    seen.push(key);
    fs.iter().for_each(|(_, f)| whole(s, f, resolve, seen));
}

/// Note `name` (every field, for `None`) under `key`.
fn add(s: &mut Notes, key: Vec<PropKey>, name: Option<&PropKey>) {
    report::record(&mut s.sites, || Noted::Struct(key.clone()));
    match (
        s.structs
            .entry(key)
            .or_insert_with(|| Crossed::Fields(BTreeSet::new())),
        name,
    ) {
        (Crossed::All, _) => {}
        (c @ Crossed::Fields(_), None) => *c = Crossed::All,
        (Crossed::Fields(f), Some(n)) => {
            f.insert(n.clone());
        }
    }
}

/// The names of the fields a noted sequence reads by name, each read
/// as a value of any kind: a cell of another layout answers what it
/// holds, a field it lacks included.
pub(crate) fn struct_any_names() -> Vec<String> {
    NOTES.with(|n| {
        let n = n.borrow();
        let names = n.structs.iter().flat_map(|(k, c)| match c {
            Crossed::All => k.iter().collect::<Vec<_>>(),
            Crossed::Fields(f) => f.iter().collect(),
        });
        names.map(PropKey::to_string_lossy_owned).collect()
    })
}

impl crate::ast::Ast {
    /// Whether the checker noted no crossing at all, of a class
    /// (`class_crossings`) or of an object type's field
    /// (`struct_crossings`): every receiver then reads at its offsets.
    #[inline]
    pub(crate) fn no_crossing(&self) -> bool {
        self.class_crossings.is_empty() && self.struct_crossings.is_empty()
    }
}
