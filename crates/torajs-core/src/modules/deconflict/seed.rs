//! 423-01 — the committed-name seed state, split from `deconflict.rs`
//! when knife D pushed it past the 500-line limit. The parent answers
//! "which decl gets which new name"; this file answers the question
//! that precedes it: which spellings are already taken, and by whom.

use crate::ast::Stmt;
use std::collections::{HashMap, HashSet};

/// The seeded name state: `hard` names collide with any injection
/// (the entry's own top-level decls); `reserved` maps an entry-level
/// import BINDING to the path it resolves from. Bindings reserve
/// their spellings up front — a namespace-injected decl of the same
/// name must deconflict even when its module happens to walk first
/// (BFS order must not decide which of the two keeps the name) — but
/// an injection FROM THE RESERVING PATH is that binding's own decl
/// (§16.2.1.6 one-set-of-bindings: `import "./se"` then
/// `import { S1 } from "./se"` shares S1), so same-path names pass.
/// An unresolvable source or two paths claiming one spelling turn
/// the name hard. A library's own value import bindings are recorded
/// apart, in `lib_values`, as its walk reaches them.
pub(in crate::modules) struct SeedNames {
    hard: HashSet<String>,
    /// the builtin names the entry imports, which keep their spelling
    /// ([`SeedNames::is_hard`])
    builtins_imported: HashSet<String>,
    pub(in crate::modules) reserved: HashMap<String, std::path::PathBuf>,
    /// a spelling a library binds as a value import → the module it
    /// binds it from ([`SeedNames::bind_lib_values`])
    lib_values: HashMap<String, std::path::PathBuf>,
}

impl SeedNames {
    /// Whether a declaration landing under `name` collides with any
    /// other: the entry's own top-level declarations, a committed
    /// injection, and every builtin name the entry does not import,
    /// an injected one (`URL`, `TextEncoder`) too. §9.1.1.5 — a
    /// library's declarations live in its own module environment, so
    /// one named like a builtin must not land at the flat top level
    /// under that name, where the entry's own reads of the builtin
    /// would reach it.
    pub(in crate::modules) fn is_hard(&self, name: &str) -> bool {
        self.hard.contains(name)
            || (crate::globals_table::is_shadowable_global(name)
                && !self.builtins_imported.contains(name))
    }

    fn reserve(&mut self, name: String, path: Option<&std::path::Path>) {
        match path {
            Some(p) if !self.hard.contains(&name) => match self.reserved.entry(name.clone()) {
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
                self.reserved.remove(&name);
                self.hard.insert(name);
            }
        }
    }

    /// A library's import bindings `names` of the module at `path` that
    /// its code reads as values. Each module has an environment of its
    /// own, so a later library binding one of the spellings from another
    /// module must move apart ([`SeedNames::lib_apart`]): the two land at
    /// one flat top level, whichever of the modules lands first. A binding
    /// only re-exported, or only named in annotations, keeps its spelling.
    pub(in crate::modules) fn bind_lib_values(
        &mut self,
        names: impl Iterator<Item = String>,
        path: Option<&std::path::Path>,
    ) {
        let Some(path) = path else { return };
        for name in names {
            self.lib_values
                .entry(name)
                .or_insert_with(|| path.to_path_buf());
        }
    }

    /// Whether an earlier library binds the value spelling `name` from a
    /// module other than `path`.
    pub(in crate::modules) fn lib_apart(&self, name: &str, path: Option<&std::path::Path>) -> bool {
        (self.lib_values.get(name)).is_some_and(|p| Some(p.as_path()) != path)
    }
}

pub(in crate::modules) fn seed_seen_names(
    ast: &crate::ast::Ast,
    base_dir: &std::path::Path,
    conditions: &[&str],
) -> SeedNames {
    let mut seed = SeedNames {
        hard: HashSet::new(),
        builtins_imported: HashSet::new(),
        reserved: HashMap::new(),
        lib_values: HashMap::new(),
    };
    for s in &ast.stmts {
        match s {
            Stmt::ImportDecl {
                source,
                named,
                default,
                namespace,
                ..
            } => {
                let path = crate::modules::resolve_path(base_dir, source, conditions).ok();
                for (orig, alias) in named {
                    let n = alias.clone().unwrap_or_else(|| orig.clone());
                    seed.reserve(n, path.as_deref());
                }
                if let Some(d) = default {
                    seed.reserve(d.clone(), path.as_deref());
                }
                if let Some(n) = namespace {
                    // The namespace ALIAS binding is entry-scope, not
                    // any lib's own decl — always hard.
                    seed.reserve(n.clone(), None);
                }
            }
            other => {
                let inner = match other {
                    Stmt::ExportDecl {
                        inner: Some(inner), ..
                    } => inner,
                    o => o,
                };
                reserve_decl_names(inner, &mut seed);
            }
        }
    }
    // only a builtin spelling the entry imports keeps it (`is_hard`)
    seed.builtins_imported = (seed.reserved.keys())
        .filter(|n| crate::globals_table::is_shadowable_global(n))
        .cloned()
        .collect();
    seed
}

/// A destructuring or multi-name declaration is a `Multi` of one
/// declaration per name it binds.
fn reserve_decl_names(s: &Stmt, seed: &mut SeedNames) {
    match s {
        Stmt::Multi(inner) => inner.iter().for_each(|s| reserve_decl_names(s, seed)),
        s => {
            if let Some(n) = crate::modules::decl_name(s) {
                seed.reserve(n, None);
            }
        }
    }
}

/// Commit one walk's INJECTED decls — hard: whoever comes later
/// collides with them. The statements are what the walk pushed, so
/// their names are the spellings that landed (a bare export's face,
/// a census mangle, a repeat's alias binding). A declaration the walk
/// did not inject is not taken: a named request injects only what it
/// asked for and their hidden deps, and a later request of the same
/// module for one of the others must land it under its own name, not
/// find it "colliding" with a spelling nothing holds.
pub(in crate::modules) fn extend_seen_with_lib(injected: &[Stmt], seed: &mut SeedNames) {
    for s in crate::ast::stmts_flat(injected) {
        if let Some(n) = crate::modules::decl_name(s) {
            seed.reserved.remove(&n);
            seed.hard.insert(n);
        }
    }
}
