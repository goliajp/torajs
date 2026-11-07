//! CommonJS modules a literal `require` names.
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
//! The slot is `any`. A module whose code is sloppy (no `"use strict"`
//! directive) compiles only inside a program of the sloppy goal: the
//! goal is one bit of the whole program.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::ast::{Ast, Expr, ExprId, Stmt};

mod load;
mod missing;
mod scaffold;

/// A literal `require` call: its arena index and its specifier.
pub(super) type Site = (usize, String);

/// The literal `require` calls among `exprs` whose `require` no scope
/// of the code binds (`stmts` are its statements): a function that
/// takes a `require` parameter, as a bundle's module wrapper does,
/// calls its own. `resolve_imports` reads the entry's sites before the
/// walk splices any module in.
pub(super) fn sites_in(ast: &Ast, exprs: Range<usize>, stmts: &[Stmt]) -> Vec<Site> {
    let found: Vec<(usize, ExprId, String)> = exprs
        .filter_map(|i| literal_require(ast, &ast.exprs[i]).map(|(c, s)| (i, c, s)))
        .collect();
    if found.is_empty() || imports(stmts, "require") {
        return Vec::new();
    }
    let free = free_sites(ast, stmts, "require");
    (found.into_iter())
        .filter(|(_, callee, _)| free.contains(callee))
        .map(|(i, _, spec)| (i, spec))
        .collect()
}

/// The callee and the specifier of a call `require("<literal>")`.
fn literal_require(ast: &Ast, e: &Expr) -> Option<(ExprId, String)> {
    let Expr::Call { callee, args } = e else {
        return None;
    };
    let [arg] = args.as_slice() else {
        return None;
    };
    match (&ast.exprs[callee.0 as usize], &ast.exprs[arg.0 as usize]) {
        (Expr::Ident(n), Expr::String(s)) if n == "require" => {
            s.as_str().map(|s| (*callee, s.to_string()))
        }
        _ => None,
    }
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

/// What a literal `require` call becomes: module `k`'s init call, or,
/// for a specifier that names no file, a throw where the call runs.
enum Target {
    Module(usize),
    Missing(String),
}

/// Load every CommonJS module the entry's `sites` reach, rewrite each
/// literal `require` into its module's init call, and declare the
/// modules at the front of the program. `files` gains each module file.
///
/// A require whose specifier names no file throws Node's
/// `MODULE_NOT_FOUND` error when it is called ([`missing`]); only then
/// does each init call carry the module that holds it (0 the entry,
/// `k + 1` module `k`), from which the error's `requireStack` is read.
pub(super) fn link(
    ast: &mut Ast,
    sites: Vec<Site>,
    base_dir: &Path,
    entry: Option<&Path>,
    conditions: &[&str],
    files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Result<(), String> {
    if sites.is_empty() {
        return Ok(());
    }
    let (mut units, paths, calls) = collect(ast, sites, base_dir, conditions, files)?;
    let track = (calls.iter()).any(|(_, _, t)| matches!(t, Target::Missing(_)));
    rewrite_calls(ast, calls, track);
    declare(ast, &mut units, &paths, entry, track)
}

/// A literal `require` call: its arena index, the module that holds it
/// (0 the entry, `k + 1` module `k`) and what it becomes.
type Call = (usize, usize, Target);

/// Load every module the `sites` reach, transitively: the modules, the
/// file of each, and every literal `require` call met on the way.
fn collect(
    ast: &mut Ast,
    sites: Vec<Site>,
    base_dir: &Path,
    conditions: &[&str],
    files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Result<(Vec<Unit>, Vec<PathBuf>, Vec<Call>), String> {
    let mut units: Vec<Unit> = Vec::new();
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut by_path: HashMap<PathBuf, usize> = HashMap::new();
    let mut calls: Vec<Call> = Vec::new();
    let mut todo: Vec<(PathBuf, usize, Vec<Site>)> = vec![(base_dir.to_path_buf(), 0, sites)];
    while let Some((dir, from, sites)) = todo.pop() {
        for (at, spec) in sites {
            let Some(path) = super::resolve_path::resolve_require(&dir, &spec, conditions)? else {
                calls.push((at, from, Target::Missing(spec)));
                continue;
            };
            let k = match by_path.get(&path) {
                Some(&k) => k,
                None => {
                    let k = units.len();
                    let (unit, own) = load::unit(ast, &path, k, files)?;
                    units.push(unit);
                    by_path.insert(path.clone(), k);
                    let own_dir = path.parent().unwrap_or(&dir).to_path_buf();
                    todo.push((own_dir, k + 1, own));
                    paths.push(path);
                    k
                }
            };
            calls.push((at, from, Target::Module(k)));
        }
    }
    Ok((units, paths, calls))
}

/// Rewrite each require call into its module's init call, or into
/// `__cjs_missing`; with `track`, each also passes the module that
/// holds it.
fn rewrite_calls(ast: &mut Ast, calls: Vec<Call>, track: bool) {
    for (at, from, target) in calls {
        let (name, mut args) = match target {
            Target::Module(k) => (format!("__cjs{k}_init"), Vec::new()),
            Target::Missing(spec) => (
                "__cjs_missing".to_string(),
                vec![ast.add_expr(Expr::String(spec.into()))],
            ),
        };
        if track {
            args.push(ast.add_expr(Expr::Number(from as f64)));
        }
        let callee = ast.add_expr(Expr::Ident(name));
        ast.exprs[at] = Expr::Call { callee, args };
    }
}

/// Declare the modules at the front of the program, each body moved
/// into its wrapper; with `track`, also the tables `__cjs_missing`
/// reads.
fn declare(
    ast: &mut Ast,
    units: &mut [Unit],
    paths: &[PathBuf],
    entry: Option<&Path>,
    track: bool,
) -> Result<(), String> {
    let mut src: String = (units.iter().enumerate())
        .map(|(k, u)| scaffold::scaffold(k, u, track, &paths[k]))
        .collect();
    if track {
        src.push_str(&missing::scaffold(entry, paths)?);
    }
    let mut stmts = crate::parser::entry::synth::parse_synth_source(ast, &src)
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
