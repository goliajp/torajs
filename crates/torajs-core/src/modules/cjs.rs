//! CommonJS modules a `require` names.
//!
//! A module's body runs once, at the first `require` that reaches it,
//! and every `require` answers what the module's `module.exports` holds
//! then. Each CommonJS module `k` becomes three declarations at the
//! front of the program: the exports slot `__cjs<k>_exports`, the state
//! `__cjs<k>_state` (0 not evaluated, 1 evaluating, 2 evaluated) and
//! `__cjs<k>_init`, which evaluates the body once and answers the slot.
//! The body itself becomes the function `__cjs<k>_body(exports,
//! module)`, so its top-level declarations are its own and a top-level
//! `return` ends it, as in Node's module wrapper.
//!
//! - `require("<literal>")` is a call of the init function. A require
//!   met while the module is evaluating (a cycle) answers the slot as it
//!   stands; one met after the body threw evaluates it again (Node's
//!   `Module._load` drops a failed module from its cache).
//! - `require(<expr>)` with any other argument is a call of
//!   `__cjs_require`, which looks the argument up, when it runs, among
//!   the requests the program can load ([`dynamic`]).
//! - `module.exports` reads and writes the slot itself; `exports` is the
//!   object the slot starts with, so writing `module.exports` leaves the
//!   properties written through `exports` behind with that object. A
//!   body that names `module` otherwise is handed an object whose
//!   `exports` property is an accessor over the slot.
//! - top-level `this` is the object the slot starts with (the wrapper
//!   is called with it as the receiver).
//! - `__filename` and `__dirname` are wrapper parameters, as in Node,
//!   bound to the module file's absolute path and its directory as they
//!   were at build time (what `bun build --compile` bakes in as well).
//! - a `require` or `module` that some scope of the code binds (a
//!   parameter, a catch binding, a declaration) is that binding: only
//!   the references no scope binds are rewritten.
//!
//! An ES module imports a CommonJS file ([`esm_import`]) and requires
//! one ([`walk`]); a require of an ES module evaluates it ([`require_esm`]).
//!
//! The slot is `any`. A module whose code is sloppy (no `"use strict"`
//! directive) compiles only inside a program of the sloppy goal: the
//! goal is one bit of the whole program.

use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::ast::{Ast, Expr, ExprId, Stmt};

mod collect;
mod dynamic;
pub(super) mod entry;
mod esm_import;
mod flow;
mod load;
mod missing;
mod require_esm;
mod scaffold;
pub(super) mod walk;
pub(super) use esm_import::{is_commonjs, is_snapshot_field};

/// A literal `require` call: its arena index and its specifier.
pub(super) type Site = (usize, String);

/// The `require` calls of some code that no scope of it binds.
#[derive(Default)]
pub(super) struct Sites {
    /// `require("<literal>")` calls
    literal: Vec<Site>,
    /// `require(<expr>)` calls whose argument is not a string literal:
    /// the arena index of each call
    dynamic: Vec<usize>,
    /// with `dynamic` calls, the code's string literals such a call may
    /// name ([`flow`]): the requests to try loading ([`dynamic`])
    strings: Vec<String>,
}

impl Sites {
    pub(super) fn is_empty(&self) -> bool {
        self.literal.is_empty() && self.dynamic.is_empty()
    }
}

/// The `require` calls among `exprs` whose `require` no scope of the
/// code binds (`stmts` are its statements): a function that takes a
/// `require` parameter, as a bundle's module wrapper does, calls its
/// own. The entry's are read by [`entry::scan`].
fn sites_in(ast: &Ast, exprs: Range<usize>, stmts: &[Stmt]) -> Sites {
    let found: Vec<Found> = (exprs.clone())
        .filter_map(|i| require_call(ast, &ast.exprs[i]).map(|(c, s)| (i, c, s)))
        .collect();
    sites_of(ast, exprs, stmts, found)
}

/// A `require` call: its arena index, its callee, and its specifier
/// when that is a string literal.
type Found = (usize, ExprId, Option<String>);

/// [`sites_in`], the calls `found` among `exprs` already.
fn sites_of(ast: &Ast, exprs: Range<usize>, stmts: &[Stmt], found: Vec<Found>) -> Sites {
    if found.is_empty() || imports(stmts, "require") {
        return Sites::default();
    }
    let free = free_sites(ast, stmts, "require");
    let mut sites = Sites::default();
    for (i, callee, spec) in found {
        match spec {
            _ if !free.contains(&callee) => {}
            Some(spec) => sites.literal.push((i, spec)),
            None => sites.dynamic.push(i),
        }
    }
    if !sites.dynamic.is_empty() {
        sites.strings = flow::strings(ast, exprs, stmts, &sites.dynamic);
    }
    sites
}

/// The callee of a call `require(<one argument>)`, and the specifier
/// when the argument is a string literal.
fn require_call(ast: &Ast, e: &Expr) -> Option<(ExprId, Option<String>)> {
    let Expr::Call { callee, args } = e else {
        return None;
    };
    let [arg] = args.as_slice() else {
        return None;
    };
    match &ast.exprs[callee.0 as usize] {
        Expr::Ident(n) if n == "require" => {}
        _ => return None,
    }
    let spec = match &ast.exprs[arg.0 as usize] {
        Expr::String(s) => s.as_str().map(str::to_string),
        _ => None,
    };
    Some((*callee, spec))
}

/// The references to `name` in `stmts` that no scope of theirs binds.
fn free_sites(ast: &Ast, stmts: &[Stmt], name: &str) -> HashSet<ExprId> {
    crate::ast::free_vars_write::free_sites_of_body(ast, stmts, name)
        .into_iter()
        .collect()
}

/// Does an import declaration among `stmts` bind `name`?
fn imports(stmts: &[Stmt], name: &str) -> bool {
    stmts.iter().any(|s| match s {
        Stmt::ImportDecl {
            default,
            namespace,
            named,
            ..
        } => {
            default.as_deref() == Some(name)
                || namespace.as_deref() == Some(name)
                || (named.iter()).any(|(n, alias)| alias.as_deref().unwrap_or(n) == name)
        }
        _ => false,
    })
}

struct Unit {
    body: Vec<Stmt>,
    uses_this: bool,
    uses_module: bool,
    /// whether the body names `__filename` or `__dirname`, and if so
    /// whether it assigns one of them
    filename: Option<bool>,
}

/// What a `require` call becomes: module `k`'s init call, a throw where
/// the call runs for a literal specifier that names no file, or a
/// lookup of a non-literal argument.
enum Target {
    Module(usize),
    Missing(String),
    Dynamic,
}

/// A `require` call: its arena index, the module that holds it (0 the
/// entry, `k + 1` module `k`) and what it becomes.
type Call = (usize, usize, Target);

/// Load every CommonJS module the `require` calls of the entry and of
/// the ES modules (`walked`, [`walk`]) reach, rewrite each call, and
/// declare the modules at the front of the program, and before them the
/// entry's own `__filename` / `__dirname` (`own` is what [`entry::scan`]
/// read). `files` gains each module file.
///
/// A require whose specifier names no file throws Node's
/// `MODULE_NOT_FOUND` error when it is called ([`missing`]), as does a
/// `require(<expr>)` whose argument names no request the program can
/// load; only then does each init call carry the module that holds it
/// (0 the entry, `k + 1` module `k`), from which the error's
/// `requireStack` is read.
pub(super) fn link(
    ast: &mut Ast,
    (own, walked): ((Sites, Option<entry::Names>), walk::Walked),
    base_dir: &Path,
    entry: Option<&Path>,
    conditions: &[&str],
    files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Result<(), String> {
    let (sites, names) = own;
    link_modules(ast, (sites, walked), base_dir, entry, conditions, files)?;
    entry::declare(ast, names, entry)
}

fn link_modules(
    ast: &mut Ast,
    (sites, walked): (Sites, walk::Walked),
    base_dir: &Path,
    entry: Option<&Path>,
    conditions: &[&str],
    files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Result<(), String> {
    if sites.is_empty() && walked.libs.is_empty() {
        return Ok(());
    }
    let entry_path = match entry {
        Some(p) => Some(
            p.canonicalize()
                .map_err(|e| format!("canonicalize {}: {e}", p.display()))?,
        ),
        None => None,
    };
    let esm = (walked.esm.iter()).map(|(p, ..)| p.clone()).collect();
    let at = (base_dir, entry_path.as_deref());
    let found = (esm, walked.failed);
    let g = collect::collect(ast, (sites, walked.libs), found, at, conditions, files)?;
    super::record::note_cjs(ast, || required(&g, &walked.esm));
    let track = (g.calls.iter()).any(|(_, _, t)| !matches!(t, Target::Module(_)));
    let dynamic = (g.calls.iter()).any(|(_, _, t)| matches!(t, Target::Dynamic));
    require_esm::rewrite(ast, &g.esm_calls, &walked.esm);
    rewrite_calls(ast, g.calls, track);
    let mut src: String = (g.units.iter().enumerate())
        .map(|(k, u)| scaffold::scaffold(k, u, track, (&g.paths[k], g.holder[k])))
        .collect();
    if track {
        src.push_str(&missing::scaffold(entry_path.as_deref(), &g.holder_files));
    }
    if dynamic {
        let esm = require_esm::calls(&walked.esm);
        src.push_str(&dynamic::scaffold(&g.table, &g.dirs, &esm));
    }
    if !walked.esm.is_empty() {
        src.push_str(&require_esm::helpers(&walked.esm));
    }
    if walked.imports {
        src.push_str(esm_import::HELPERS);
    }
    declare(ast, g.units, &src)
}

/// The modules `g` loaded and its `require` calls, the ES modules a
/// require names among them (`esm`), as the module records read them.
fn required(g: &collect::Graph, esm: &[(PathBuf, String)]) -> super::record::Required {
    let holder = |h: usize| h.checked_sub(1).map(|h| g.holder_files[h].clone());
    let to = |t: &Target| match t {
        Target::Module(k) => Some(g.paths[*k].clone()),
        Target::Missing(_) | Target::Dynamic => None,
    };
    let calls = (g.calls.iter()).map(|(at, from, t)| (*at, holder(*from), to(t)));
    let esm_calls = (g.esm_calls.iter())
        .map(|(at, e, from)| (*at, Some(PathBuf::from(from)), Some(esm[*e].0.clone())));
    (g.paths.clone(), calls.chain(esm_calls).collect())
}

/// Rewrite each require call into its module's init call,
/// `__cjs_missing` or `__cjs_require`; with `track`, each also passes
/// the module that holds it.
fn rewrite_calls(ast: &mut Ast, calls: Vec<Call>, track: bool) {
    for (at, from, target) in calls {
        let (name, mut args) = match target {
            Target::Module(k) => (format!("__cjs{k}_init"), Vec::new()),
            Target::Missing(spec) => (
                "__cjs_missing".to_string(),
                vec![ast.add_expr(Expr::String(spec.into()))],
            ),
            Target::Dynamic => {
                let Expr::Call { args, .. } = &ast.exprs[at] else {
                    unreachable!("a require site is a call");
                };
                ("__cjs_require".to_string(), args.clone())
            }
        };
        if track {
            args.push(ast.add_expr(Expr::Number(from as f64)));
        }
        let callee = ast.add_expr(Expr::Ident(name));
        ast.exprs[at] = Expr::Call { callee, args };
    }
}

/// Parse the declarations `src` at the front of the program, moving
/// each module's body into its wrapper.
fn declare(ast: &mut Ast, mut units: Vec<Unit>, src: &str) -> Result<(), String> {
    let mut stmts = crate::parser::entry::synth::parse_synth_source(ast, src)
        .map_err(|e| format!("CommonJS module scaffold parse: {e}"))?;
    for s in &mut stmts {
        if let Stmt::FnDecl { name, body, .. } = s
            && let Some(k) = (name.strip_prefix("__cjs"))
                .and_then(|r| r.strip_suffix("_body"))
                .and_then(|r| r.parse::<usize>().ok())
        {
            *body = std::mem::take(&mut units[k].body);
        }
    }
    ast.stmts.splice(0..0, stmts);
    Ok(())
}

#[cfg(test)]
#[path = "cjs_tests.rs"]
mod tests;
