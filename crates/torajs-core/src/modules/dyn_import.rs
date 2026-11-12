//! Dynamic-import (§13.3.10) candidate collection + dispatcher
//! synthesis.
//!
//! Every `import(<expr>)` call site — string literal or not — parses
//! to `__torajs_dyn_import(<expr>)` (see
//! `parser/primary_atoms.rs::parse_primary_dyn_import`). This module
//! gives that name a body:
//!
//! 1. [`collect_candidates`] — the AOT candidate table, webpack
//!    context-module style narrowed to EXACT literals: every string
//!    literal in the entry file that resolves to a module file is a
//!    candidate specifier. The resolver bakes each candidate through
//!    the same namespace-injection lane the static `import * as ns`
//!    form uses (`__dyn_ns_c<k>` aliases bind the same synthetic
//!    top-level `let`).
//! 2. `super::dyn_import_dispatcher::synth_dispatcher` — the runtime
//!    half, per §13.3.10 evaluation:
//!    ToString(specifier) with an abrupt completion rejecting the
//!    promise (step 7 IfAbruptRejectPromise), an exact-match table
//!    probe, and a miss rejecting with a TypeError.
//!
//! Recorded subset boundaries (all LOUD or reject-at-runtime, never
//! silent-wrong):
//! - Candidates are EAGER: a baked module's top-level bindings load
//!   whether or not the `import()` ever runs — same posture as the
//!   pre-existing eager literal form.
//! - A specifier string built at runtime that never appears as one
//!   literal in the source (`'./a' + '_b.js'` concatenation) is not
//!   in the table — the call rejects. Prefix-directory scanning
//!   (webpack's ContextModule) is the follow-up that would widen this.
//! - A `.json` file is a candidate only through a literal spelled as
//!   an `import()` specifier; one reached through a binding
//!   (`const p = "./d.json"; import(p)`) is not in the table.
//! - A candidate whose UNMANGLABLE names (see [`unmanglable::unmanglable_names`])
//!   collide with the entry's own top-level names, its imports, or an
//!   earlier candidate's injected face is DROPPED (rejects at
//!   runtime): the 423-01 deconflict census renames colliding
//!   unrequested Fn/Let decls at walk time, but a name the census
//!   cannot rename would redeclare — and a speculative candidate must
//!   never turn a valid program into a compile error. A collision
//!   inside a candidate's TRANSITIVE imports is outside this check
//!   (same boundary as before: only the candidate's own file is
//!   speculatively parsed).

use crate::ast::{Ast, Expr, Stmt};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use super::dyn_import_poison::speculative_probe;
use super::export_faces::collect_own_export_names;
use super::resolve_path::find_module_file;
use super::{WorkItem, decl_name};

mod reserved_names;
mod specifiers;
mod unmanglable;
use reserved_names::entry_reserved_names;
use specifiers::{import_call_specifiers, import_call_synthetic_requests, names_builtin};
use unmanglable::unmanglable_names;

/// The dispatcher FnDecl's name. Parser-minted at every `import()`
/// call site; no user identifier can collide (double-underscore
/// reserve).
pub(super) const DISPATCHER_NAME: &str = "__torajs_dyn_import";

/// What the dispatcher answers for one candidate specifier.
pub(super) enum DynTarget {
    /// The candidate loaded: resolve with its `__dyn_ns_c<k>`
    /// namespace (unless the link poisoned it — `poisoned_candidates`).
    /// A source module (`json: false`) asked for with `type: "json"`
    /// rejects instead.
    Namespace { ns: String, json: bool },
    /// A text or bytes module of the file the specifier names, read
    /// ahead for an `import()` whose options are a literal asking for
    /// it (`load_text`): answered only when the call asks for `kind`.
    Synthetic {
        ns: String,
        kind: super::load_text::Synthetic,
    },
    /// The file exists but is not module code tr compiles — ParseModule
    /// failed (§16.2.1.6 HostLoadImportedModule; a lex / parse error or
    /// a §16.2.1.1 top-level early error): reject with a SyntaxError
    /// carrying the reason. It is never queued, so nothing of it
    /// injects.
    SyntaxError(String),
}

/// The `(specifier literal, target)` table the dispatcher matches
/// against.
pub(super) type DynTable = Vec<(String, DynTarget)>;

/// Queue every candidate module onto the BFS worklist under a
/// `__dyn_ns_c<k>` namespace alias (bound as a top-level `let` like a
/// static `import * as ns`) and answer the
/// `(specifier literal, alias)` table the dispatcher matches against.
/// No-op (empty table) when the entry has no dynamic import.
pub(super) fn seed_candidates(
    ast: &Ast,
    base_dir: &Path,
    work: &mut VecDeque<WorkItem>,
    conditions: &[&str],
) -> DynTable {
    let mut table: DynTable = Vec::new();
    // one module, one namespace object (§16.2.1.10), however many
    // spellings name it
    let mut ns_by_path: HashMap<PathBuf, String> = HashMap::new();
    if ast.dyn_import_present {
        for (k, (lit, probe)) in collect_candidates(ast, base_dir, conditions)
            .into_iter()
            .enumerate()
        {
            let target = match probe {
                Ok(path) => {
                    let json = path.extension().is_some_and(|e| e == "json");
                    let ns = match ns_by_path.get(&path) {
                        Some(ns) => ns.clone(),
                        None => {
                            let ns = format!("__dyn_ns_c{k}");
                            ns_by_path.insert(path.clone(), ns.clone());
                            work.push_back(WorkItem::namespace(path, ns.clone()));
                            ns
                        }
                    };
                    DynTarget::Namespace { ns, json }
                }
                Err(msg) => DynTarget::SyntaxError(format!("module '{lit}' failed to load: {msg}")),
            };
            table.push((lit, target));
        }
        // the arms that answer a text or bytes request come first
        let mut synthetic = seed_synthetic(ast, base_dir, work, conditions, table.len());
        synthetic.append(&mut table);
        table = synthetic;
    }
    table
}

/// Queue the text and bytes module of every relative specifier an
/// `import()` asks for one with literal options, under `__dyn_ns_c<k>`
/// aliases numbered from `first`, and answer their rows. One that names
/// no file has no row: its request fails as an unread one.
fn seed_synthetic(
    ast: &Ast,
    base_dir: &Path,
    work: &mut VecDeque<WorkItem>,
    conditions: &[&str],
    first: usize,
) -> DynTable {
    use super::load_text::marked;
    let mut out: DynTable = Vec::new();
    let mut ns_by_path: HashMap<PathBuf, String> = HashMap::new();
    for (lit, kind) in import_call_synthetic_requests(ast) {
        if !(lit.starts_with("./") || lit.starts_with("../")) {
            continue;
        }
        let Ok(Some(path)) = find_module_file(base_dir, &marked(kind, lit), conditions) else {
            continue;
        };
        let ns = match ns_by_path.get(&path) {
            Some(ns) => ns.clone(),
            None => {
                let ns = format!("__dyn_ns_c{}", first + out.len());
                ns_by_path.insert(path.clone(), ns.clone());
                work.push_back(WorkItem::namespace(path, ns.clone()));
                ns
            }
        };
        out.push((lit.to_string(), DynTarget::Synthetic { ns, kind }));
    }
    out
}

/// Scan the entry file's expression arena for string literals that
/// resolve to loadable module files. Must run BEFORE the BFS pops any
/// lib (the arena then only holds the entry's expressions).
///
/// A `.json` file is a candidate only when its literal is spelled as
/// some `import()` call's specifier argument: any string naming a data
/// file (`readFileSync("./data.json")`) would otherwise compile the
/// whole document into the program.
///
/// A candidate is accepted when:
/// - the literal is relative (`./` / `../`) — bare names are package
///   specifiers, absolute paths are not module code we bake — or it
///   is an `import()` specifier naming a built-in module whose body
///   waits for its import ([`names_builtin`]; any other stays a miss);
/// - it resolves to an existing file ([`find_module_file`], which
///   probes extensions and `index` files in bun's order). A file tr
///   cannot load yet (`.cts`, an invalid `.json` document, ...) is
///   a candidate that rejects with that reason;
/// - a speculative parse succeeds (the file may be any bytes — a
///   candidate must not turn the build into a parse error). A file
///   that lexes / parses wrong, or trips a module top-level early
///   error, is still a candidate: one that REJECTS with a SyntaxError
///   (`Err(reason)` here, `DynTarget::SyntaxError` in the table) —
///   §16.2.1.6 HostLoadImportedModule's failed ParseModule, which a
///   miss's TypeError would misname (test262 `eval-script-code-
///   target`: a Script-only body imported as a module). One whose own
///   `type: "json"` request reaches a source file rejects the same way
///   (the load fails, as `json_requests::check` fails it on a walk);
/// - its UNMANGLABLE names don't collide with the entry's reserved
///   names or an earlier candidate's injected face (see module doc);
///   every other collision deconflicts at walk time.
fn collect_candidates(
    ast: &Ast,
    base_dir: &Path,
    conditions: &[&str],
) -> Vec<(String, Result<PathBuf, String>)> {
    let mut reserved = entry_reserved_names(ast, base_dir, conditions);
    let mut seen_lits: HashSet<&str> = HashSet::new();
    // the row each file's first spelling made: a later spelling of the
    // same file answers the same module
    let mut claimed: HashMap<PathBuf, usize> = HashMap::new();
    let mut out: Vec<(String, Result<PathBuf, String>)> = Vec::new();
    let specifiers = import_call_specifiers(ast);
    for e in &ast.exprs {
        let Expr::String(lit) = e else { continue };
        // A specifier with a lone surrogate names no file.
        let Some(lit) = lit.as_str() else { continue };
        let builtin = names_builtin(lit, &specifiers);
        if !(builtin || lit.starts_with("./") || lit.starts_with("../")) {
            continue;
        }
        if !seen_lits.insert(lit) {
            continue;
        }
        let path = match find_module_file(base_dir, lit, conditions) {
            // a JSON module injects only its default binding, under a
            // minted name, so it has no face to reserve
            Ok(Some(path)) if path.extension().is_some_and(|e| e == "json") => {
                if specifiers.contains(lit) {
                    let doc = match claimed.get(&path) {
                        Some(&i) => out[i].1.clone(),
                        None => {
                            claimed.insert(path.clone(), out.len());
                            super::load_json::read_document(&path, "import").map(|_| path)
                        }
                    };
                    out.push((lit.to_string(), doc));
                }
                continue;
            }
            Ok(Some(path)) => path,
            Ok(None) => continue,
            Err(msg) => {
                out.push((lit.to_string(), Err(msg)));
                continue;
            }
        };
        if let Some(&i) = claimed.get(&path) {
            let first = out[i].1.clone();
            out.push((lit.to_string(), first));
            continue;
        }
        let probe = match speculative_probe(&path) {
            Some(Ok(probe)) => probe,
            Some(Err(msg)) => {
                claimed.insert(path, out.len());
                out.push((lit.to_string(), Err(msg)));
                continue;
            }
            None => continue,
        };
        let dir = path.parent().unwrap_or(base_dir);
        if let Err(msg) = super::load_json::json_requests::check(&probe.stmts, dir, conditions) {
            claimed.insert(path, out.len());
            out.push((lit.to_string(), Err(msg)));
            continue;
        }
        if unmanglable_names(&probe)
            .iter()
            .any(|n| reserved.blocks(n, &path))
        {
            continue;
        }
        // Reserve this candidate's whole injected face for later
        // candidates: a namespace request floods EVERY top-level decl
        // into the entry (not just exports), so a later candidate's
        // unmanglable name colliding with any of them would redeclare.
        // Export faces ride along for the aliased spellings.
        for s in &probe.stmts {
            let inner = match s {
                Stmt::ExportDecl {
                    inner: Some(inner), ..
                } => inner,
                other => other,
            };
            if let Some(n) = decl_name(inner) {
                reserved.by_path.remove(&n);
                reserved.hard.insert(n);
            }
        }
        for n in collect_own_export_names(&probe.stmts) {
            reserved.by_path.remove(&n);
            reserved.hard.insert(n);
        }
        claimed.insert(path.clone(), out.len());
        out.push((lit.to_string(), Ok(path)));
    }
    out
}

#[cfg(test)]
mod tests;
