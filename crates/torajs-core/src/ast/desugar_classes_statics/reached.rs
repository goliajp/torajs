//! Which static-field slots must be the storage of their class object's
//! own entry.
//!
//! A static field is an own data property of its class object (§15.7.14
//! step 31, DefineField on F). `C.n` reads and writes the
//! `__sf_<C>__<n>` global; the class object's entry for `n` is a cell
//! over that global (`__torajs_class_static_field_bind`) when the
//! program can reach the class object as a value, so both spellings
//! meet one storage. A program that cannot reach it keeps the copy the
//! entry is defined with, and the slot keeps its main-local home.
//!
//! The class object is reached through its name used as a value (bound,
//! passed, returned, keyed into: any use other than a member access, an
//! `instanceof` target, a `typeof` operand or an `in` target), and
//! through `constructor` (an instance's or a prototype's) or
//! `new.target`, which can hand out any class. The marking covers a
//! whole extends family: a subclass object's [[Prototype]] is its
//! parent's class object.

use super::ClassIndexEntry;
use super::*;
use std::collections::{HashMap, HashSet};

/// The `__sf_` slots whose class object the program can reach.
pub(in crate::ast) fn reached_static_slots(
    ast: &Ast,
    class_index: &[ClassIndexEntry],
) -> HashSet<String> {
    let own_fields: HashMap<&str, Vec<&PropKey>> = class_index
        .iter()
        .filter(|e| !ast.eval_unit_classes.contains(&e.1))
        .map(|e| {
            let fields = (e.5.iter())
                .filter_map(|si| match si {
                    StaticInit::Field(sf) => Some(&sf.name),
                    StaticInit::Block(_) => None,
                })
                .collect();
            (e.1.as_str(), fields)
        })
        .collect();
    if own_fields.values().all(|f| f.is_empty()) {
        return HashSet::new();
    }
    let reached = if hands_out_any_class(ast) {
        own_fields.keys().copied().collect()
    } else {
        reached_by_name(ast, class_index, &own_fields)
    };
    let mut out = HashSet::new();
    for c in reached {
        for name in own_fields.get(c).into_iter().flatten() {
            out.insert(format!("__sf_{c}__{}", mangle_key(name)));
        }
    }
    out
}

/// Whether the program reads `constructor` or `new.target`: either can
/// answer the class object of any class.
fn hands_out_any_class(ast: &Ast) -> bool {
    ast.exprs.iter().any(|e| match e {
        Expr::Member { name, .. } | Expr::OptChain { name, .. } => name == "constructor",
        Expr::String(s) => s.as_bytes() == b"constructor",
        Expr::NewTarget => true,
        _ => false,
    })
}

/// The classes whose name the program uses as a value, closed over
/// their extends families.
fn reached_by_name<'a>(
    ast: &Ast,
    class_index: &'a [ClassIndexEntry],
    own_fields: &HashMap<&'a str, Vec<&PropKey>>,
) -> HashSet<&'a str> {
    // Ident uses that only name the class: a member access, an
    // `instanceof` target, a `typeof` operand, an `in` target.
    let mut naming: HashSet<u32> = HashSet::new();
    for e in &ast.exprs {
        match e {
            Expr::Member { obj, .. } | Expr::OptChain { obj, .. } => {
                naming.insert(obj.0);
            }
            Expr::InstanceOf { rhs, .. } => {
                naming.insert(rhs.0);
            }
            Expr::TypeOf { expr } => {
                naming.insert(expr.0);
            }
            Expr::Call { callee, args } if matches!(ast.get_expr(*callee), Expr::Ident(n) if n == "__torajs_in_op") => {
                if let Some(obj) = args.get(1) {
                    naming.insert(obj.0);
                }
            }
            _ => {}
        }
    }
    // a heritage `extends A` reaches A only through its subclass, which
    // the family closure below covers
    crate::ast::ns_alias::walk_stmts(&ast.stmts, &mut |s| {
        if let Stmt::ClassDecl {
            parent: Some(p), ..
        } = s
        {
            naming.insert(p.0);
        }
    });
    let classes: HashMap<&str, &'a str> = class_index
        .iter()
        .filter(|e| own_fields.contains_key(e.1.as_str()))
        .map(|e| (e.1.as_str(), e.1.as_str()))
        .collect();
    let mut stack: Vec<&'a str> = (ast.exprs.iter().enumerate())
        .filter(|(i, _)| !naming.contains(&(*i as u32)))
        .filter_map(|(_, e)| match e {
            Expr::Ident(n) => classes.get(n.as_str()).copied(),
            _ => None,
        })
        .collect();
    let parent: HashMap<&'a str, &'a str> = class_index
        .iter()
        .filter_map(|e| e.3.as_deref().map(|p| (e.1.as_str(), p)))
        .collect();
    let mut out: HashSet<&'a str> = HashSet::new();
    while let Some(c) = stack.pop() {
        if !out.insert(c) {
            continue;
        }
        if let Some(p) = parent.get(c).and_then(|p| classes.get(p)) {
            stack.push(p);
        }
        stack.extend((parent.iter()).filter(|(_, p)| **p == c).map(|(ch, _)| *ch));
    }
    out
}
