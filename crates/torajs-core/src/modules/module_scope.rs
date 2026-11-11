//! §16.2.1.6 — module scope over the flat top level.
//!
//! The resolver injects every module's statements into one list, so
//! a name one module declares is spelled at the top level for all of
//! them: a lib reading `A` where only the entry declared `A` resolved
//! to the entry's binding, where a module's own environment record
//! (ModuleDeclarationInstantiation step 16, GetBindingValue §9.1.1.5)
//! has no binding and the read throws ReferenceError — test262
//! `module-code/instn-iee-bndng-*` read the entry's function through
//! an indirect export's module and expected exactly that throw.
//!
//! Each module's visible set is its own top-level declarations (the
//! spellings the census left in its section, hidden dependencies
//! included), the import bindings its clauses made, and the global
//! object; every other module's declaration or import binding is
//! foreign. A free
//! `Ident` in the module's statements naming a foreign declaration is
//! recorded in `Ast::module_foreign_reads`, and the checker turns it
//! into the unresolvable-Reference lane (`undeclared_reads`: `Any`,
//! a catchable ReferenceError, `typeof` answering "undefined").
//!
//! A free reference in a library naming a builtin global (an `Ident`
//! or a `New`'s class) that only some other module binds is the
//! global object's property, not an unresolvable one: it goes in
//! `Ast::synth_global_refs` instead, so the builtin-shadow rename
//! leaves it on the builtin when the entry's own binding of that
//! name moves apart.
//!
//! Never marked: a synthesized spelling (`is_synthesized_dunder` —
//! the resolver's own `__reex_*` / `__nsdefault_*` / mangles) and a
//! namespace alias (its object literal lands in the exporting
//! module's section, not the importer's). The entry's visible set
//! also holds the spellings bound without a walk
//! (`entry_self_bindings`) and both sides of every repeat alias, whose
//! reads `follow_aliases` rewrites after the splice.
//!
//! Runs after the worklist drains and before the splice, while each
//! module's statements are still keyed by path.

use super::inject_export::decl_name;
use super::resolve_state::ResolveState;
use super::static_resolution::EntrySeed;
use crate::ast::{Ast, ExprId, Stmt, foreign_ref_sites, is_synthesized_dunder};
use crate::globals_table::is_shadowable_global;
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub(super) fn mark_foreign_reads(ast: &mut Ast, st: &ResolveState, entry_seed: &EntrySeed) {
    if st.injections_by_path.is_empty() {
        return;
    }
    let (all, visible_by_path, entry_visible) = visible_sets(ast, st, entry_seed);
    let mut marks: Vec<ExprId> = Vec::new();
    let mut global_refs: Vec<ExprId> = Vec::new();
    for (path, stmts) in &st.injections_by_path {
        let (globals, foreign): (HashSet<String>, HashSet<String>) = all
            .difference(&visible_by_path[path.as_path()])
            .cloned()
            .partition(|n| is_shadowable_global(n));
        for s in stmts {
            if !foreign.is_empty() {
                marks.extend(foreign_ref_sites(ast, s, &foreign, false));
            }
            if !globals.is_empty() {
                global_refs.extend(foreign_ref_sites(ast, s, &globals, true));
            }
        }
    }
    ast.synth_global_refs.extend(global_refs);
    let foreign: HashSet<String> = all.difference(&entry_visible).cloned().collect();
    if !foreign.is_empty() {
        for s in &ast.stmts {
            marks.extend(foreign_ref_sites(ast, s, &foreign, false));
        }
    }
    ast.module_foreign_reads.extend(marks);
}

type VisibleSets<'a> = (
    HashSet<String>,
    HashMap<&'a Path, HashSet<String>>,
    HashSet<String>,
);

/// Every markable declaration name in the program, each library
/// module's visible set (its own declarations plus the import
/// bindings its clauses made), and the entry's.
fn visible_sets<'a>(ast: &Ast, st: &'a ResolveState, entry_seed: &EntrySeed) -> VisibleSets<'a> {
    let mut visible_by_path: HashMap<&Path, HashSet<String>> = st
        .injections_by_path
        .iter()
        .map(|(p, stmts)| {
            (
                p.as_path(),
                stmts.iter().filter_map(top_decl_name).collect(),
            )
        })
        .collect();
    let entry_decls: HashSet<String> = ast.stmts.iter().filter_map(top_decl_name).collect();
    let mut all: HashSet<String> = entry_decls.clone();
    for d in visible_by_path.values() {
        all.extend(d.iter().cloned());
    }
    // An import binding is a name of its importer alone, like a
    // declaration: `export { A as B } from "./entry"` binds no `B` in
    // the module that writes it, whatever the entry imported it as.
    all.extend(entry_seed.import_bindings.iter().cloned());
    all.extend(st.entry_self_bindings.iter().cloned());
    // A repeat request's alias declaration (`const later = first`)
    // lands in the EXPORTING module's section; it is the requester's
    // name, put back below for the modules that imported it.
    for (later, _) in &st.repeat_aliases {
        all.insert(later.clone());
        for v in visible_by_path.values_mut() {
            v.remove(later);
        }
    }
    for n in st.ledger.nested.iter().filter(|n| n.imported) {
        all.insert(n.binding.clone());
        if let Some(v) = visible_by_path.get_mut(n.requester.as_path()) {
            v.insert(n.binding.clone());
        }
    }
    all.retain(|n| !st.ns.accums.contains_key(n) && !is_synthesized_dunder(ast, n));
    let mut entry_visible = entry_decls;
    entry_visible.extend(entry_seed.import_bindings.iter().cloned());
    entry_visible.extend(st.entry_self_bindings.iter().cloned());
    for (later, first) in &st.repeat_aliases {
        entry_visible.insert(later.clone());
        entry_visible.insert(first.clone());
    }
    (all, visible_by_path, entry_visible)
}

/// A statement's top-level declaration name, through the `export`
/// wrapper the entry's statements still carry at this point.
fn top_decl_name(s: &Stmt) -> Option<String> {
    match s {
        Stmt::ExportDecl { inner: Some(d), .. } => decl_name(d),
        _ => decl_name(s),
    }
}
