//! A `require` of an ES module (Node's "Loading ECMAScript modules using
//! `require()`"): the require evaluates the module and its graph, if
//! that has not happened yet, and answers its namespace object.
//!
//! The ES module walk links the module as `import defer * as
//! __cjs_esm<e> from "<file>"` would (`defer_phase`): its body waits in
//! a function that runs once, and the require becomes a call of
//! `__cjs_esm<e>_load`, which reads the deferred namespace's keys (that
//! evaluates the module, or throws what its evaluation threw) and
//! answers the module's namespace object. The function is parsed from
//! source, so the binding it reads is one the program spells: a
//! CommonJS module's body is a function, and a top-level binding a
//! function reads becomes a global only when the program spells it
//! (`ssa_lower_toplevel_globals`). Which
//! files a literal require reaches is known only by reading the
//! CommonJS modules, which the link loads after the walk, so the walk
//! reads them once more apart from the program ([`Discovery`]) to find
//! the ES modules among them.
//!
//! Where Node differs: an ES module that some import also reaches
//! evaluates where the module graph puts it, so a require that runs
//! before that answers its namespace before its body has run, where
//! Node evaluates it at the require.

use std::collections::HashSet;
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
    /// the entry file's absolute path once the walk started
    entry: Option<PathBuf>,
}

impl Discovery {
    /// Follow the literal requests `todo` (the directory each resolves
    /// against, its specifier) through the CommonJS files they reach: a
    /// deferred namespace request for each ES module met that no
    /// require named before. A file that does not resolve or parse is
    /// the link's to report.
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
            let mut scratch = Ast::default();
            scratch.sloppy_script_goal = ast.sloppy_script_goal;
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
                Err(_) => {}
            }
        }
        out
    }
}

/// Rewrite each require `calls` names an ES module (its arena index, the
/// module's index in `esm`) into the call [`calls`] spells.
pub(super) fn rewrite(ast: &mut Ast, calls: &[(usize, usize)], esm: &[(PathBuf, String, String)]) {
    for &(at, e) in calls {
        let callee = ast.add_expr(Expr::Ident(load_fn(&esm[e].1)));
        ast.exprs[at] = Expr::Call {
            callee,
            args: Vec::new(),
        };
    }
}

fn load_fn(alias: &str) -> String {
    format!("{alias}_load")
}

/// The call that answers each ES module of `esm` (its file, the binding
/// of its deferred namespace and of its namespace object).
pub(super) fn calls(esm: &[(PathBuf, String, String)]) -> Vec<String> {
    (esm.iter())
        .map(|(_, alias, _)| format!("{}()", load_fn(alias)))
        .collect()
}

/// The load function of each ES module of `esm` (module doc).
pub(super) fn helpers(esm: &[(PathBuf, String, String)]) -> String {
    (esm.iter())
        .map(|(_, alias, ns)| {
            format!(
                "function {}(): any {{\n  Reflect.ownKeys({alias});\n  return {ns};\n}}\n",
                load_fn(alias)
            )
        })
        .collect()
}
