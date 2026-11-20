//! A TS `declare` field of a class (`declare x: T;`).
//!
//! It names an inherited field and defines nothing at run time: the
//! instance keeps the parent's slot and the value the parent stored in
//! it. The declared type is only compared with the parent's
//! ([`super::redeclared`]); a read goes through the parent's slot
//! ([`declared_view`]).

use super::{inherited_names, members};
use crate::ast::desugar_classes_super::ClassIndexEntry;
use crate::ast::type_ann::absent::{nullable_inner_boxes, slot_is_any};
use crate::ast::type_ann::kw;
use crate::ast::type_ann::nullish::nullish_marker;
use crate::ast::{Ast, PropKey};
use std::collections::{HashMap, HashSet};

/// A `declare` field no ancestor declares is a property that stays
/// absent until assigned, which no slot holds yet.
pub(in crate::ast) fn refuse_unparented_declares(
    ast: &Ast,
    class_index: &[ClassIndexEntry],
    own: &HashMap<String, (Option<String>, HashSet<String>)>,
) {
    if ast.field_modifiers.declared.is_empty() {
        return;
    }
    for (_, cname, _, parent, fields, .., decl_id) in class_index {
        let inherited = parent.as_deref().map(|p| inherited_names(own, p));
        for (f, _) in fields {
            let named = |i: &HashSet<String>| i.contains(f.lossy().as_ref());
            if ast.field_modifiers.is_declared(*decl_id, f)
                && !inherited.as_ref().is_some_and(named)
            {
                panic!(
                    "`declare` field `{}` of class `{cname}`, which no parent class declares \
                     — not yet supported",
                    f.lossy()
                );
            }
        }
    }
}

/// The type a class's `declare` field reads as, when it is not the
/// parent's slot type. The slot holds whatever the parent's type
/// admits, not only the declared type (`x: number | string = "s"`
/// under `declare x: number` holds "s"), so a read typed as the
/// declared type would convert a value the slot may not have. A slot
/// that holds a boxed value reads as `any` through the declaring class,
/// which keeps the value as it is and runs every use on it as the spec
/// does; `any` is laid out as that slot is, so every class's view of
/// the instance stays one layout. `None` keeps the parent's type: the
/// declared type admits the same values, or the slot is not boxed.
fn declared_view(
    ast: &Ast,
    parent: Option<&str>,
    field: &PropKey,
    parent_ann: &str,
    own_ann: &str,
) -> Option<&'static str> {
    let (pt, ot) = (parent_ann.trim(), own_ann.trim());
    let set = |t| members(t).into_iter().collect::<HashSet<_>>();
    if kw::is_any(pt) || set(pt) == set(ot) {
        return None;
    }
    let nullable = nullish_marker(pt).and_then(|(_, r)| r.strip_suffix(')'));
    let boxed = slot_is_any(pt)
        || nullable.is_some_and(|t| nullable_inner_boxes(t) && !plain_optional(ast, parent, field));
    boxed.then_some(kw::ANY)
}

/// The flattened fields of the class `entry` declares, each field it
/// `declare`s over an inherited one given its [`declared_view`]. A
/// declared field never appends a slot of its own (the flattening keeps
/// the parent's or refuses it), so the slot it names is the inherited one.
pub(in crate::ast) fn declared_views(
    ast: &Ast,
    entry: &ClassIndexEntry,
    mut combined: Vec<(PropKey, String)>,
) -> Vec<(PropKey, String)> {
    let (_, _, _, parent, fields, _, _, _, _, decl_id) = entry;
    for (field, own) in fields {
        if !ast.field_modifiers.is_declared(*decl_id, field) {
            continue;
        }
        if let Some(at) = combined.iter().position(|(n, _)| n == field)
            && let Some(view) = declared_view(ast, parent.as_deref(), field, &combined[at].1, own)
        {
            combined[at].1 = view.to_string();
        }
    }
    combined
}

/// Whether a class on the chain from `class` up marks `field` as a
/// plain optional member (`x?: number`), whose slot is an f64 and not
/// a box.
fn plain_optional(ast: &Ast, class: Option<&str>, field: &PropKey) -> bool {
    let plain = &ast.optional_members.plain;
    let mut seen = HashSet::new();
    let mut at = class;
    while let Some(c) = at.filter(|c| seen.insert(*c)) {
        if plain.contains(&(c.to_string(), field.clone())) {
            return true;
        }
        at = ast.class_parents.get(c).and_then(|p| p.as_deref());
    }
    false
}

#[cfg(test)]
mod tests {
    use crate::ast::{PropKey, Stmt};

    /// The type the flattened class `D` gives its field `f`.
    fn field_of_d(src: &str, f: &str) -> String {
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        crate::ast::desugar_classes(&mut ast);
        let fields = (ast.stmts.iter())
            .find_map(|s| match s {
                Stmt::TypeDecl { name, fields, .. } if name == "D" => Some(fields),
                _ => None,
            })
            .expect("D");
        let key = PropKey::from(f);
        (fields.iter().find(|(k, _)| *k == key))
            .map(|(_, t)| t.clone())
            .expect("field")
    }

    #[test]
    fn a_narrower_declare_over_a_boxed_slot_reads_as_any() {
        let src = "class B { x: number | string = 1; u: number | undefined = 2; }\n\
                   class D extends B { declare x: number; declare u: number; }\n";
        assert_eq!(field_of_d(src, "x"), "any");
        assert_eq!(field_of_d(src, "u"), "any");
    }

    #[test]
    fn an_unboxed_slot_or_the_same_type_keeps_the_parents_type() {
        let src = "class B { x?: number; s: string | null = null; y: number | string = 1; }\n\
                   class D extends B { declare x: number; declare s: string; \
                   declare y: string | number; }\n";
        assert_eq!(field_of_d(src, "x"), "__undef(number)");
        assert_eq!(field_of_d(src, "s"), "__null(string)");
        assert_ne!(field_of_d(src, "y"), "any");
    }
}
