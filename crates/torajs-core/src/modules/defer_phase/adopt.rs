//! The modules a CommonJS `require` of an ES module may have to evaluate
//! ahead of the place the module graph gives them (Node's "Loading
//! ECMAScript modules using `require()`"): main imports `c.cjs`, then
//! `e.mjs`, and `c.cjs` requires `e.mjs`. The require evaluates `e.mjs`
//! and every module it reaches that has not evaluated, and the module
//! graph skips them at their own place.
//!
//! Such a module's section already sits at its place in the program, so
//! it moves into an evaluation function of its own, as a waiting module
//! of an `import defer` group does: its declarations stay where they
//! are, the initializations of its `let` / `const` / `var` and its other
//! statements move into the function (`lib_walk::defer_init`), and its
//! place calls the function, which runs it once. A required module
//! moves with every module it reaches but the entry, built-in modules
//! included (one implemented in TypeScript has a section and a place in
//! the graph like any other): one of those that has evaluated is
//! skipped, one evaluating makes the require throw (its evaluation is
//! under way, or one it runs below is), and the rest evaluate at the
//! require in request order.
//!
//! A module moves only when nothing observable moves with it
//! (`dyn_body::splits_at`). One the required module reaches that does
//! not (a class declaration, say) stays at its place, and the require
//! counts it as evaluating from program start until its place ran
//! (`plan::count_windows`): a require after that place evaluates the
//! rest, one before it throws `ERR_REQUIRE_CYCLE_MODULE`. When the
//! required module itself does not move, or it reaches a module an
//! `import()` holds the body of, nothing moves for it. A required module
//! whose graph holds a top-level `await`, through any request, moves
//! nowhere: Node's require throws `ERR_REQUIRE_ASYNC_MODULE` for it,
//! evaluated or not.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::ast::{Ast, Stmt};

use super::super::dyn_body::DynBodies;
use super::super::graph::ModuleGraph;
use super::DeferState;
use super::foreign;

#[derive(Default)]
pub(super) struct Adopted {
    /// each module that moves, and the statements its function runs
    pub(super) bodies: Vec<(PathBuf, Vec<Stmt>)>,
    /// the required modules whose graph holds a top-level `await`
    pub(super) asynchronous: HashSet<PathBuf>,
}

/// The modules that move for the groups a require opened, and the
/// required modules a require of throws `ERR_REQUIRE_ASYNC_MODULE` for.
/// `early` holds the waiting modules an asynchronous dependency pulled
/// back to their place.
pub(super) fn adopt(
    ast: &mut Ast,
    d: &DeferState,
    graph: &ModuleGraph,
    by_path: &mut HashMap<PathBuf, Vec<Stmt>>,
    entry_path: Option<&PathBuf>,
    early: &HashSet<usize>,
    dyn_bodies: &DynBodies,
) -> Adopted {
    let waits = |p: &PathBuf| d.waiting_of.get(p).is_some_and(|k| !early.contains(k));
    let srcs: HashSet<&str> = d.groups.iter().map(|g| g.src.as_str()).collect();
    let mut out = Adopted::default();
    let mut moved: HashSet<PathBuf> = HashSet::new();
    let required = (d.groups.iter()).filter(|g| g.aliases.iter().any(|a| foreign::is_require(a)));
    for g in required {
        let tla = |p: &PathBuf| match d.waiting_of.get(p).filter(|k| !early.contains(k)) {
            Some(&k) => d.waiting[k].body.iter().any(|s| suspends(ast, s)),
            None => {
                let alias = d.dyn_owned.get(p).map(String::as_str);
                (by_path.get(p).into_iter().flatten())
                    .chain(dyn_bodies.collected_body(p, alias))
                    .any(|s| suspends(ast, s))
            }
        };
        // a deferred request's module holding a top-level `await` is one
        // its importer evaluates (§16.2.1.5.3.2), so every request counts
        if reach(graph, &g.root, entry_path, true).iter().any(tla) {
            out.asynchronous.insert(g.root.clone());
            continue;
        }
        if waits(&g.root) || d.dyn_owned.contains_key(&g.root) || entry_path == Some(&g.root) {
            continue;
        }
        let reach = reach(graph, &g.root, entry_path, false);
        if reach.iter().any(|p| d.dyn_owned.contains_key(p)) {
            continue;
        }
        // a built-in module tr implements natively has no section
        let todo: Vec<&PathBuf> = (reach.iter())
            .filter(|p| !waits(p) && !moved.contains(*p))
            .filter(|p| !crate::modules::load_builtin::is_builtin(p) || by_path.contains_key(*p))
            .collect();
        let movable = |p: &PathBuf| {
            let section = by_path.get(p).map_or(&[][..], Vec::as_slice);
            let own: Vec<Stmt> = (section.iter())
                .filter(|s| !is_src(s, &srcs))
                .cloned()
                .collect();
            crate::modules::dyn_body::splits_at(ast, &own, true, p)
        };
        if todo.contains(&&g.root) && !movable(&g.root) {
            continue;
        }
        let todo: Vec<PathBuf> = todo.into_iter().filter(|p| movable(p)).cloned().collect();
        for p in todo {
            moved.insert(p.clone());
            let section = by_path.entry(p.clone()).or_default();
            out.bodies.push((p.clone(), take_body(ast, section, &srcs)));
        }
    }
    out
}

/// `root` and every module its evaluation reaches (through any request
/// when `deferred`), but the entry, which no require evaluates.
fn reach(
    graph: &ModuleGraph,
    root: &Path,
    entry: Option<&PathBuf>,
    deferred: bool,
) -> Vec<PathBuf> {
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut out = Vec::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(p) = todo.pop() {
        if Some(&p) == entry || !seen.insert(p.clone()) {
            continue;
        }
        let next = match deferred {
            true => graph.requests(&p),
            false => graph.eval_requests(&p),
        };
        todo.extend(next.iter().cloned());
        out.push(p);
    }
    out
}

/// A top-level `await` or `for await`; a function declaration's body is
/// its own.
fn suspends(ast: &Ast, s: &Stmt) -> bool {
    !matches!(s, Stmt::FnDecl { .. }) && crate::ast::stmt_suspends(ast, s)
}

/// The ordinary namespace object of a deferred namespace's module,
/// which exists before any module evaluates (`land_groups`).
fn is_src(s: &Stmt, srcs: &HashSet<&str>) -> bool {
    matches!(s, Stmt::LetDecl { name, .. } if srcs.contains(name.as_str()))
}

/// Moves the statements of `section` that evaluate into the body its
/// function runs, the initialization of each declaration among them.
fn take_body(ast: &mut Ast, section: &mut Vec<Stmt>, srcs: &HashSet<&str>) -> Vec<Stmt> {
    let mut body = Vec::new();
    let mut kept = Vec::new();
    for mut s in std::mem::take(section) {
        if is_src(&s, srcs) {
            kept.push(s);
        } else if crate::modules::inject_export::declares_nothing(ast, &s) {
            body.push(s);
        } else if let Stmt::LetDecl { init, .. } = &s
            && crate::modules::dyn_body::init_waits(ast, &s)
        {
            let init = *init;
            let mut deferred = crate::modules::dyn_body::Deferred {
                stmts: &mut body,
                inits: true,
            };
            let one = std::slice::from_mut(&mut s);
            crate::modules::lib_walk::defer_init::defer(ast, one, init, false, &mut deferred);
            kept.push(s);
        } else {
            kept.push(s);
        }
    }
    *section = kept;
    body
}
