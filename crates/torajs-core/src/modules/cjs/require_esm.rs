//! A `require` of an ES module (Node's "Loading ECMAScript modules using
//! `require()`"): the require evaluates the module and its graph, if
//! that has not happened yet, and answers its namespace object.
//!
//! The ES module walk links the module as `import defer * as
//! __cjs_esm<e> from "<file>"` would (`defer_phase`): its body waits in
//! a function that runs once, `__cjs_esm<e>` is the module's status
//! record, and the require becomes a call of `__cjs_esm<e>_load`, which
//! answers the module's namespace object once it evaluated (evaluating
//! it first if nothing has yet, or throwing what its evaluation threw).
//! A module the module graph evaluates after the requiring code
//! evaluates at the require, and its place skips it
//! (`defer_phase::adopt`); a module whose evaluation is under way throws
//! Node's `ERR_REQUIRE_CYCLE_MODULE` error, and one whose graph holds a
//! top-level `await` its `ERR_REQUIRE_ASYNC_MODULE` error
//! (`defer_phase::foreign`). The function is parsed from
//! source, so the binding it reads is one the program spells: a
//! CommonJS module's body is a function, and a top-level binding a
//! function reads becomes a global only when the program spells it
//! (`ssa_lower_toplevel_globals`). Which
//! files a literal require reaches is known only by reading the
//! CommonJS modules, which the link loads after the walk, so the walk
//! reads them once more apart from the program ([`Discovery`]) to find
//! the ES modules among them.
//!
//! Where Node differs: a module the graph evaluates later that cannot
//! move out of its place (`adopt`: a class declaration, say) throws the
//! cycle error at a require that runs before its place, where Node
//! evaluates it at the require (one that cannot move costs nothing at a
//! require after its place); and the require stack of the
//! `ERR_REQUIRE_ASYNC_MODULE` message names only the requiring file,
//! where Node names each CommonJS module whose require led there.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::{load, sites_in};
use crate::ast::{Ast, Expr};
use crate::modules::resolve_path::resolve_require;
use crate::modules::work_item::WorkItem;

/// The binding of the deferred namespace of the `e`-th ES module a
/// require names.
pub(super) fn alias(e: usize) -> String {
    format!("__cjs_esm{e}")
}

/// The CommonJS files a walk has read for the ES modules their literal
/// requires name, and those ES modules in the order it met them.
#[derive(Default)]
pub(super) struct Discovery {
    seen: HashSet<PathBuf>,
    pub(super) esm: Vec<PathBuf>,
    /// the CommonJS files that do not load, and why
    pub(super) failed: HashMap<PathBuf, load::Failure>,
    /// the entry file's absolute path once the walk started
    entry: Option<PathBuf>,
}

impl Discovery {
    /// Follow the literal requests `todo` (the directory each resolves
    /// against, its specifier) through the CommonJS files they reach: a
    /// deferred namespace request for each ES module met that no
    /// require named before. A file that does not resolve is the link's
    /// to report; one that does not load joins `failed`, and a require
    /// of it throws why where it runs (`collect`).
    pub(super) fn follow(
        &mut self,
        ast: &Ast,
        mut todo: Vec<(PathBuf, String)>,
        entry: Option<&Path>,
        conditions: &[&str],
    ) -> Vec<WorkItem> {
        if self.entry.is_none() {
            self.entry = entry.and_then(|p| p.canonicalize().ok());
        }
        let mut out = Vec::new();
        while let Some((dir, spec)) = todo.pop() {
            let Ok(Some(path)) = resolve_require(&dir, &spec, conditions) else {
                continue;
            };
            if path.extension().is_some_and(|e| e == "json")
                || self.entry.as_ref() == Some(&path)
                || !self.seen.insert(path.clone())
            {
                continue;
            }
            let mut scratch = Ast {
                sloppy_script_goal: ast.sloppy_script_goal,
                ..Ast::default()
            };
            match load::parse_module(&mut scratch, &path, &mut Vec::new()) {
                Ok(None) => {
                    let alias = alias(self.esm.len());
                    self.esm.push(path.clone());
                    out.push(WorkItem {
                        deferred: true,
                        ..WorkItem::namespace(path, alias)
                    });
                }
                Ok(Some((at, body))) => {
                    let sites = sites_in(&scratch, at..scratch.exprs.len(), &body);
                    let d = path.parent().unwrap_or(&path).to_path_buf();
                    todo.extend(sites.literal.into_iter().map(|(_, s)| (d.clone(), s)));
                }
                Err(f) => {
                    self.failed.insert(path, f);
                }
            }
        }
        out
    }
}

/// Rewrite each require `calls` names an ES module (its arena index, the
/// module's index in `esm`, the file that holds the require) into a
/// call of the module's load function.
pub(super) fn rewrite(ast: &mut Ast, calls: &[(usize, usize, String)], esm: &[(PathBuf, String)]) {
    for (at, e, from) in calls {
        let callee = ast.add_expr(Expr::Ident(load_fn(&esm[*e].1)));
        let from = ast.add_expr(Expr::String(from.as_str().into()));
        ast.exprs[*at] = Expr::Call {
            callee,
            args: vec![from],
        };
    }
}

fn load_fn(alias: &str) -> String {
    format!("{alias}_load")
}

/// The call that answers each ES module of `esm` (its file and the
/// binding of its status record) for a `require(<expr>)` of the holder
/// `__from` ([`super::dynamic`]).
pub(super) fn calls(esm: &[(PathBuf, String)]) -> Vec<String> {
    (esm.iter())
        .map(|(_, alias)| format!("{}(__cjs_files[__from])", load_fn(alias)))
        .collect()
}

/// The load function of each ES module of `esm` (module doc), told the
/// file of the code that requires it.
pub(super) fn helpers(esm: &[(PathBuf, String)]) -> String {
    (esm.iter())
        .map(|(file, alias)| {
            format!(
                "function {}(__from: string): any {{\n  return __torajs_require_esm({alias}, {}, __from);\n}}\n",
                load_fn(alias),
                super::missing::js_string(&file.to_string_lossy()),
            )
        })
        .collect()
}
