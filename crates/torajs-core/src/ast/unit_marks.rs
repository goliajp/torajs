//! Where each built-in declaration came from, and the conservative
//! unit mode (`TORAJS_UNIT_CONSERVATIVE=1`).
//!
//! A built-in module compiled apart from the program cannot know which
//! of its exported classes the program extends. The conservative mode
//! compiles the whole program as one still, but treats every class a
//! unit module exports, and each ancestor of one, as open: every method
//! and accessor face it declares takes a vtable slot, a call through a
//! receiver of that static class reads the slot, and none of the unit
//! modules' declarations is dropped for being unreferenced. With the
//! switch off none of the sets below is filled.

use super::{Ast, Expr, Stmt};
use std::collections::{HashMap, HashSet};

/// Each declaration a built-in module landed → that module's name
/// (`events`, `internal/buffer`).
pub(crate) type BuiltinDecls = HashMap<String, String>;

/// The built-in modules a unit would be compiled from.
const UNIT_MODULES: [&str; 5] = [
    "events",
    "internal/buffer",
    "stream",
    "stream/promises",
    "http",
];

#[derive(Debug, Clone, Default)]
pub struct UnitMarks {
    /// Whether the conservative mode is on; read once, before the walk.
    pub on: bool,
    /// The class declarations (`decl_id`) a unit module exports.
    pub exported: HashSet<u32>,
    /// The open classes: those `exported` names and their ancestors.
    pub open: HashSet<String>,
    /// Whether a slot call through an open class calls its `__vd_`
    /// declaration (`TORAJS_VD_ALIAS=1`); read once, with `on`.
    pub vd: bool,
}

/// Only the literal `1` turns the mode on; a mistyped switch reads as off.
pub(crate) fn switch() -> bool {
    std::env::var("TORAJS_UNIT_CONSERVATIVE").as_deref() == Ok("1")
}

/// Whether `TORAJS_VD_ALIAS=1` asks for the `__vd_` calls: only the
/// literal `1` does, and only under the conservative mode (`on`); asked
/// for without it, the build stops instead of reading the switch as off.
pub(crate) fn vd_switch(on: bool) -> Result<bool, String> {
    let vd = std::env::var("TORAJS_VD_ALIAS").as_deref() == Ok("1");
    if vd && !on {
        return Err("TORAJS_VD_ALIAS=1 needs TORAJS_UNIT_CONSERVATIVE=1".to_string());
    }
    Ok(vd)
}

/// The name of the unit module at the built-in virtual path `path`.
fn unit_module(path: &std::path::Path) -> Option<&str> {
    let name = path
        .to_str()?
        .strip_prefix(crate::modules::load_builtin::SCHEME)?;
    UNIT_MODULES.contains(&name).then_some(name)
}

/// Record the classes the module at `path` exports, when the mode is on
/// and the module is a unit module; `section` is its parsed body.
pub(crate) fn note_exports(ast: &mut Ast, path: &std::path::Path, section: &[Stmt]) {
    if !ast.units.on || unit_module(path).is_none() {
        return;
    }
    let classes: HashMap<&str, u32> = (section.iter())
        .map(|s| match s {
            Stmt::ExportDecl { inner: Some(s), .. } => &**s,
            s => s,
        })
        .filter_map(|s| match s {
            Stmt::ClassDecl { name, decl_id, .. } => Some((name.as_str(), *decl_id)),
            _ => None,
        })
        .collect();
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
        if let Some(Stmt::ClassDecl { decl_id, .. }) = inner.as_deref() {
            ast.units.exported.insert(*decl_id);
        }
        let default = (*default_expr).and_then(|e| match ast.get_expr(e) {
            Expr::Ident(n) => Some(n.clone()),
            _ => None,
        });
        let names = named.iter().map(|(n, _)| n.clone()).chain(default);
        let ids: Vec<u32> = names
            .filter_map(|n| classes.get(n.as_str()).copied())
            .collect();
        ast.units.exported.extend(ids);
    }
}

/// The declarations of `builtin_decls` outside every unit module, when
/// the mode is on; `None` when it is off.
pub(crate) fn outside_units(ast: &Ast, builtin_decls: &BuiltinDecls) -> Option<BuiltinDecls> {
    ast.units.on.then(|| {
        (builtin_decls.iter())
            .filter(|(_, m)| !UNIT_MODULES.contains(&m.as_str()))
            .map(|(n, m)| (n.clone(), m.clone()))
            .collect()
    })
}

/// Settle the open classes: each class whose declaration a unit module
/// exports, and every ancestor of one.
pub(super) fn settle_open(
    ast: &mut Ast,
    classes: &[super::desugar_classes_super::ClassIndexEntry],
    parents: &HashMap<String, Option<String>>,
) {
    if ast.units.exported.is_empty() {
        return;
    }
    let mut open = HashSet::new();
    for (_, name, .., id) in classes {
        if !ast.units.exported.contains(id) {
            continue;
        }
        let mut cur = Some(name.clone());
        while let Some(c) = cur {
            if !open.insert(c.clone()) {
                break;
            }
            cur = parents.get(&c).cloned().flatten();
        }
    }
    ast.units.open = open;
}

/// Add to `slots` every method name an open class declares, keeping it
/// sorted and free of repeats.
pub(super) fn open_slots(
    open: &HashSet<String>,
    method_owners: &HashMap<String, Vec<String>>,
    slots: &mut Vec<String>,
) {
    if open.is_empty() {
        return;
    }
    let declared = (method_owners.iter())
        .filter(|(_, owners)| owners.iter().any(|c| open.contains(c)))
        .map(|(n, _)| n.clone());
    slots.extend(declared);
    slots.sort();
    slots.dedup();
}
