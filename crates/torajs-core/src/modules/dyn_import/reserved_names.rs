//! The entry's top-level names a dynamic-import candidate must not
//! shadow.

use crate::ast::{Ast, Stmt};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::modules::{decl_name, resolve_path};

/// Top-level names a candidate's injected exports must not shadow.
/// `hard` holds the entry's own decls (export-wrapped included) and
/// namespace aliases; `by_path` maps a static import BINDING to the
/// path it resolves from — a binding is that path's own decl
/// (§16.2.1.6 one-set-of-bindings), so a dyn candidate for the SAME
/// path revisiting the same spelling is not a collision (the ns walk
/// reuses the already-injected decl through the ledger). Same
/// posture as `deconflict::SeedNames`.
pub(super) struct ReservedNames {
    pub(super) hard: HashSet<String>,
    pub(super) by_path: std::collections::HashMap<String, PathBuf>,
}

impl ReservedNames {
    pub(super) fn blocks(&self, name: &str, candidate_path: &Path) -> bool {
        self.hard.contains(name) || self.by_path.get(name).is_some_and(|p| p != candidate_path)
    }

    fn reserve_binding(&mut self, name: String, path: Option<&Path>) {
        match path {
            Some(p) if !self.hard.contains(&name) => match self.by_path.entry(name.clone()) {
                std::collections::hash_map::Entry::Occupied(e) => {
                    if e.get() != p {
                        e.remove();
                        self.hard.insert(name);
                    }
                }
                std::collections::hash_map::Entry::Vacant(v) => {
                    v.insert(p.to_path_buf());
                }
            },
            _ => {
                self.by_path.remove(&name);
                self.hard.insert(name);
            }
        }
    }
}

pub(super) fn entry_reserved_names(
    ast: &Ast,
    base_dir: &Path,
    conditions: &[&str],
) -> ReservedNames {
    let mut names = ReservedNames {
        hard: HashSet::new(),
        by_path: std::collections::HashMap::new(),
    };
    for s in &ast.stmts {
        let inner = match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => inner,
            other => other,
        };
        if let Some(n) = decl_name(inner) {
            names.by_path.remove(&n);
            names.hard.insert(n);
        }
        if let Stmt::ImportDecl {
            source,
            named,
            default,
            namespace,
            ..
        } = s
        {
            let path = resolve_path(base_dir, source, conditions).ok();
            for (orig, alias) in named {
                let n = alias.clone().unwrap_or_else(|| orig.clone());
                names.reserve_binding(n, path.as_deref());
            }
            if let Some(d) = default {
                names.reserve_binding(d.clone(), path.as_deref());
            }
            if let Some(ns) = namespace {
                // The namespace ALIAS binding is entry-scope, not any
                // lib's own decl — always hard.
                names.reserve_binding(ns.clone(), None);
            }
        }
    }
    names
}
