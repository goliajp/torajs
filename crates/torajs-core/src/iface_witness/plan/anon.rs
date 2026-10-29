//! Object types written in place (`function f(x: { val: number })`).
//!
//! Such a type is as structural as a declared one: a class instance
//! whose members match it is one of its values. A class that cannot
//! be read at the type's own field offsets (a getter, a method, a
//! field laid out elsewhere) needs the witness rows a declaration
//! gets, so each distinct written shape no declaration already names
//! is planned as an interface under a synthetic name, declared only
//! when some class needs a row for it.

use std::collections::BTreeSet;

use crate::ast::{Ast, PropKey, Stmt};

/// A written object type: its synthetic interface name and fields.
pub(in crate::iface_witness) struct Anon {
    pub name: String,
    pub fields: Vec<(PropKey, String)>,
}

/// Every object type an annotation writes in place — a parameter, a
/// return or a binding — whose members are all required and that no
/// declaration in `declared` spells member for member.
pub(super) fn candidates(
    ast: &Ast,
    eq: &crate::ast::vtable_slot::ann_eq::AnnEq<'_>,
    declared: &[&[(PropKey, String)]],
) -> Vec<Anon> {
    let mut spellings: BTreeSet<String> = BTreeSet::new();
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        match s {
            Stmt::FnDecl {
                params,
                return_type,
                ..
            } => {
                let anns = params.iter().map(|p| &p.type_ann).chain([return_type]);
                spellings.extend(anns.flatten().cloned());
            }
            Stmt::LetDecl {
                type_ann: Some(a), ..
            } => {
                spellings.insert(a.clone());
            }
            _ => {}
        }
        crate::ast_closure_param_tag::push_child_stmts(s, &mut stack);
    }
    let mut out: Vec<Anon> = Vec::new();
    for ann in spellings {
        let Some(fields) = crate::ast_collect_fn_closure_init::inlobj_fields(&ann) else {
            continue;
        };
        if fields.is_empty() || fields.iter().any(|(_, optional, _)| *optional) {
            continue;
        }
        let fields: Vec<(PropKey, String)> = (fields.into_iter())
            .map(|(k, _, a)| (PropKey::from(k.as_str()), a))
            .collect();
        let same = |d: &[(PropKey, String)]| {
            d.len() == fields.len()
                && d.iter()
                    .zip(&fields)
                    .all(|((dk, da), (k, a))| dk == k && eq.same(da, a))
        };
        if declared.iter().any(|d| same(d)) || out.iter().any(|o| same(&o.fields)) {
            continue;
        }
        out.push(Anon {
            name: format!("__inlobj_iface_{}", out.len()),
            fields,
        });
    }
    out
}
