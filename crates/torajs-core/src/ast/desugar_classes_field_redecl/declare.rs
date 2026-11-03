//! A TS `declare` field of a class (`declare x: T;`).
//!
//! It names an inherited field and defines nothing at run time: the
//! instance keeps the parent's slot and the value the parent stored in
//! it. The declared type is only compared with the parent's
//! ([`super::redeclared`]); a read takes the parent's slot.

use super::inherited_names;
use crate::ast::Ast;
use crate::ast::desugar_classes_super::ClassIndexEntry;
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
