//! Phase K.2 — cross-file imports.
//!
//! Walks the main file's `ImportDecl`s, reads the targeted files, parses
//! them into the same `Ast` arena via `parser::parse_into` (so ExprIds
//! stay coherent), and prepends each imported file's requested
//! `export`-wrapped declarations to the main file's stmts. Imports are
//! resolved breadth-first, spliced back in dependency post-order (ES
//! §16.2.1.5 — a module body runs after every module it requests; see
//! `modules/graph.rs`); the visited set keys on the canonicalized
//! absolute path so cyclic imports terminate naturally.
//!
//! Subset boundary (P13 sub-step ship chain progressively lifts these):
//!   - `import { a, b as c } from "./y"` — supported (K.2 baseline)
//!   - `import x from "./y"` — supported (P13-S1; pairs with `export
//!     default <expr>`)
//!   - `import * as ns from "./y"` — supported (P13-S2; lib's every
//!     value export injects under its original name and a synthetic
//!     `let ns = { … }` object literal lands after)
//!   - `import "./y"` — supported (P13-S3; lib's top-level stmts inject
//!     in source order, no symbols bound on the importer side)
//!   - `export { a, b } from "./y"` — supported (P13-S4; lib b's
//!     re-export pushes a nested BFS load of y with the request
//!     translated through the lib's optional alias clause)
//!   - `export * from "./y"` — supported; a star preserves names, so the
//!     importer's own request forwards to y minus whatever b exports
//!     itself, and a namespace request walks y into the SAME namespace
//!     accumulator
//!   - `export * as ns from "./y"` — supported; exposes exactly one
//!     name, whose value is y's namespace object
//!   - `export { a, b }` (inline, no source) — rejected (no module
//!     relationship; a plain re-bind of in-scope names; out of K.2
//!     scope)
//!
//! Behaviour notes:
//!   - A module body runs once (§16.2.1.5). The first named / default /
//!     namespace request to walk a lib injects its non-`export`
//!     statements in source order beside the requested exports, the
//!     declarations they reach riding the hidden-dependency lane (see
//!     `repeat_request::evaluation_role`). Exports nobody requested
//!     still inject only when something injected reads them.
//!   - For side-effect imports (`import "./y"`), the lib's full top-
//!     level statement list IS injected in source order (P13-S3). When
//!     the same lib is visited via both forms, whichever walk comes
//!     first runs the body and the other injects bindings only.
//!   - Lib's `export type T = ...` declarations are always injected,
//!     irrespective of whether the importer listed `T` in its named
//!     list — TS itself doesn't require type names to appear in the
//!     value-import list, and check.rs needs the `TypeDecl` to resolve
//!     return-type annotations on imported functions.
//!   - `as <alias>` renames the injected decl AND rewrites a fn's
//!     free self-references to the new spelling (the old K.2 corner —
//!     a renamed recursive fn read its original name, no longer in
//!     scope — closed when 421-04 multi-alias fan-out landed). One
//!     decl injects per importer-visible spelling: `import { fa,
//!     fa as renamed }` binds both, the plain spelling keeping the
//!     original decl, fn aliases deep-cloning, const aliases binding
//!     by reference.

use crate::ast::Ast;
use std::path::{Path, PathBuf};
use work_item::WorkItem;

/// One named entry in an `import` clause: `(orig_name, alias)`. `alias`
/// is `Some` for `import { foo as bar }`, `None` otherwise.
pub(super) type NamedImport = (String, Option<String>);

/// Resolve every `import` in `ast` by reading + parsing the target file
/// and injecting its requested named exports as top-level declarations
/// at the front of `ast.stmts`.
///
/// Returns `(canonical_path, source_bytes)` for every file visited (BFS
/// order, deduplicated); `tr run`'s cache key covers them all, so an edit
/// to any imported file invalidates the main file's slot.
///
/// `entry` is the entry file itself when it has one (stdin has none): a
/// request that names it on the side-effect lane (`import "./self"`, or a
/// lib's `export { x } from "./entry"`) evaluates nothing extra — the entry
/// IS the program — where a lib walk would splice a second copy in front.
///
/// `conditions` are the `exports` / `imports` conditions a package entry
/// is matched against: [`DEFAULT_CONDITIONS`] plus any the command line added.
pub fn resolve_imports(
    ast: &mut Ast,
    base_dir: &Path,
    entry: Option<&Path>,
    conditions: &[&str],
) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    ast.census.closed_console_modules = false;
    // before any walk reads the entry's requests: the entry's binding
    // census (`deconflict::seed_seen_names`) keys each import binding
    // on the module it names, and a text request names its text
    // module, not the file's source module
    load_text::mark(&mut ast.stmts);
    record::note_entry(ast, base_dir, entry, conditions);
    ast.units.on = ast.units.unit.is_some() || crate::ast::unit_marks::switch();
    // a unit's slot calls stay calls to their declarations whatever the
    // switch says: the program linking the unit binds them
    ast.units.vd = crate::ast::unit_marks::vd_switch(ast.units.on)? || ast.units.unit.is_some();
    ast.units.opaque =
        crate::ast::unit_marks::opaque_switch(ast.units.on)? || ast.units.unit.is_some();
    if (ast.units.unit.as_ref())
        .is_some_and(|u| u.source == crate::ast::unit_marks::UnitSource::Dynamic)
    {
        // the getter a dynamic unit exports is its one entry
        let entry = crate::ast::unit_marks::DYNAMIC_ENTRY;
        ast.units.faces.insert(entry.to_string());
    }
    if ast.units.unit.is_none() {
        ast.units.tags = crate::ast::unit_marks::tags::from_env(ast.units.on, ast.units.vd)?;
        let tags = ast.units.tags.as_deref();
        crate::ast::unit_marks::stub::read_env(&mut ast.units.stubs, tags)?;
    } else if (ast.units.unit.as_ref())
        .is_some_and(|u| u.deps.contains(&crate::ast::unit_marks::ERROR_UNIT))
    {
        // a unit compiled against the hierarchy's unit lands its stubs
        ast.units.error_stub_mut().request_carried()?;
    }
    // once, before `dyn_body::resolve` copies the entry for its second
    // walk, which then reaches the same accessor
    import_meta::bind_entry(ast, base_dir, entry)?;
    let own = cjs::entry::scan(ast);
    let mut closed_console_modules = false;
    let walk = |ast: &mut Ast, off| {
        ast.census.closed_console_modules = false;
        let assembled = walk::walk(ast, &own.0, base_dir, entry, conditions, off)?;
        closed_console_modules = assembled.as_ref().is_some_and(|(_, _, closed)| *closed);
        Ok(assembled.map(|(walked, wanted, _)| (walked, wanted)))
    };
    let (mut files, builtin_exprs, builtin_decls, test_decls, cjs) = dyn_body::resolve(ast, walk)?;
    crate::ast::unit_marks::tags::name_hidden(&mut ast.units.tags, &builtin_decls);
    crate::ast::lower_builtin_wrapper_calls(ast, &builtin_exprs, &builtin_decls, &test_decls);
    let closed_console_modules = closed_console_modules && own.1.is_none();
    cjs::link(ast, (own, cjs), base_dir, entry, conditions, &mut files)?;
    ast.census.closed_console_modules = closed_console_modules;
    Ok(files)
}

/// The source of the built-in module `name` written in full as
/// TypeScript, as the pieces it concatenates; `None` for one tr
/// synthesizes or does not implement.
pub fn builtin_source_pieces(name: &str) -> Option<&'static [&'static str]> {
    load_builtin::sources::ts_source(name)
}

mod ambient_class;
mod assemble;
mod bench_alias;
mod cjs;
pub(crate) mod dead_lib_exprs;
mod declaration;
mod deconflict;
mod default_binding;
mod defer_phase;
mod dyn_body;
mod dyn_import;
mod dyn_import_dispatcher;
mod dyn_import_eval;
mod dyn_import_options;
mod dyn_import_poison;
mod entry_namespace;
mod export_faces;
mod graph;
pub mod import_meta;
mod inject_export;
mod lib_walk;
pub(crate) mod load_builtin;
mod load_json;
mod load_lib;
mod load_text;
mod module_scope;
mod namespace_objlit;
mod ns_tables;
pub mod record;
mod repeat_request;
mod resolve_helpers;
mod resolve_path;
mod resolve_state;
pub(crate) mod splice;
mod split_decls;
mod static_resolution;
pub mod symbol;
pub mod test_patterns;
pub mod tsconfig;
mod types_lane;
mod walk;
mod work_item;
pub(crate) use assemble::TestDecls;
pub(crate) use dead_lib_exprs::sweep as sweep_dead_exprs;
use inject_export::{decl_name, inject_bare_exported_decl, inject_export_inner};
use lib_walk::{LibRequest, walk_lib_stmt};
use load_lib::seed_requests;
use resolve_helpers::{NsAccum, queue_reexport, queue_star_reexport};
use resolve_path::resolve_path;
pub use resolve_path::{DEFAULT_CONDITIONS, find_import};
