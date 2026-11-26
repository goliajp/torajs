//! What a built-in module, or the injected hierarchy compiled as a
//! unit, exports: the classes and functions a unit's callers reach.

use super::{Ast, UNIT_MODULES};
use crate::ast::{Expr, Stmt};
use std::collections::HashMap;

/// The name of the built-in module at the virtual path `path`.
fn builtin_module(path: &std::path::Path) -> Option<&str> {
    path.to_str()?
        .strip_prefix(crate::modules::load_builtin::SCHEME)
}

/// Record what the built-in module at `path` exports; `section` is its
/// parsed body. Under the conservative mode, the classes a unit module
/// exports; for the unit being compiled, or for each unit module under
/// the opaque mode, its exported functions and classes by name.
pub(crate) fn note_exports(ast: &mut Ast, path: &std::path::Path, section: &[Stmt]) {
    let Some(module) = builtin_module(path) else {
        return;
    };
    let own = (ast.units.unit.as_ref()).is_some_and(|u| u.module == module);
    let marks = ast.units.on && (UNIT_MODULES.contains(&module) || own);
    if !own && !marks {
        return;
    }
    // outside a unit, the opaque mode takes every unit module's faces
    let faces = own || (marks && ast.units.opaque && ast.units.unit.is_none());
    for (name, class) in exported_decls(ast, section) {
        if let Some(id) = class.filter(|_| marks) {
            ast.units.exported.insert(id);
        }
        if faces {
            ast.units.faces.insert(name);
        }
    }
}

/// Record what the unit compiled from the injected hierarchy exports:
/// every class of `injected`, and the init of each one's prologue.
pub(crate) fn note_error_hierarchy(ast: &mut Ast, injected: &[Stmt]) {
    let Some(unit) = ast.units.unit.clone() else {
        return;
    };
    for s in injected {
        if let Stmt::ClassDecl { name, decl_id, .. } = s {
            ast.units.exported.insert(*decl_id);
            ast.units.faces.insert(name.clone());
            ast.units.faces.insert(unit.class_init_name(name));
        }
    }
}

/// The function and class declarations of `section` its exports name:
/// each one's name, and a class's `decl_id`.
fn exported_decls(ast: &Ast, section: &[Stmt]) -> Vec<(String, Option<u32>)> {
    let decls: HashMap<&str, Option<u32>> = (section.iter())
        .map(|s| match s {
            Stmt::ExportDecl { inner: Some(s), .. } => &**s,
            s => s,
        })
        .filter_map(|s| match s {
            Stmt::ClassDecl { name, decl_id, .. } => Some((name.as_str(), Some(*decl_id))),
            Stmt::FnDecl { name, .. } => Some((name.as_str(), None)),
            _ => None,
        })
        .collect();
    let mut out = Vec::new();
    for s in section {
        let Stmt::ExportDecl {
            inner,
            named,
            default_expr,
            source: None,
            ..
        } = s
        else {
            continue;
        };
        let own = match inner.as_deref() {
            Some(Stmt::ClassDecl { name, .. } | Stmt::FnDecl { name, .. }) => Some(name.clone()),
            _ => None,
        };
        let default = (*default_expr).and_then(|e| match ast.get_expr(e) {
            Expr::Ident(n) => Some(n.clone()),
            _ => None,
        });
        let names = named.iter().map(|(n, _)| n.clone()).chain(default);
        for n in own.into_iter().chain(names) {
            if let Some(&class) = decls.get(n.as_str()) {
                out.push((n, class));
            }
        }
    }
    out
}
