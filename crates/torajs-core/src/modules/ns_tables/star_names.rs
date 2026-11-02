//! The names `export * from` clauses leave out of a namespace object.
//!
//! The walk pours every module a star reaches into one accumulator,
//! first claim winning, so two stars handing on different bindings
//! under one name kept the first. §16.2.1.6.3 ResolveExport calls such
//! a name ambiguous, and GetModuleNamespace (§16.2.1.10) leaves it out
//! of [[Exports]]. Reaching the SAME binding by two paths is not
//! ambiguous. This replays ResolveExport over each walked module's
//! export entries and drops the ambiguous names from the objects.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::ast::{ExportStar, Stmt};
use crate::modules::{NsAccum, is_builtin_module_source, resolve_path};

/// A module's export entries (§16.2.1.7 ParseModule).
struct Entries {
    /// export name → the binding (module, local name) it names
    local: Vec<(String, (PathBuf, String))>,
    /// export name → module and import name; `None` imports the
    /// namespace object
    indirect: Vec<(String, PathBuf, Option<String>)>,
    star: Vec<PathBuf>,
}

/// One ResolveExport answer. `Unknown`: a module on the way was never
/// walked or spells a specifier that does not resolve, so no verdict.
#[derive(Clone, PartialEq)]
enum Resolution {
    Binding(PathBuf, Option<String>),
    Ambiguous,
    Null,
    Unknown,
}

/// The export entries of every module the walk loaded; `None` for one
/// whose entries cannot be read off its statements.
#[derive(Default)]
pub(in crate::modules) struct ExportTables(HashMap<PathBuf, Option<Entries>>);

impl ExportTables {
    /// Note the module at `path` (statements `section`, specifiers
    /// relative to `dir`) on its first load.
    pub(in crate::modules) fn note(
        &mut self,
        path: &Path,
        section: &[Stmt],
        dir: &Path,
        conditions: &[&str],
    ) {
        if !self.0.contains_key(path) {
            let entries = entries(path, section, dir, conditions);
            self.0.insert(path.to_path_buf(), entries);
        }
    }

    fn resolve(&self, m: &Path, name: &str, set: &mut Vec<(PathBuf, String)>) -> Resolution {
        if set.iter().any(|(p, n)| p == m && n == name) {
            return Resolution::Null;
        }
        set.push((m.to_path_buf(), name.to_string()));
        let Some(Some(e)) = self.0.get(m) else {
            return Resolution::Unknown;
        };
        if let Some((_, (p, local))) = e.local.iter().find(|(n, _)| n == name) {
            return Resolution::Binding(p.clone(), Some(local.clone()));
        }
        if let Some((_, p, import)) = e.indirect.iter().find(|(n, _, _)| n == name) {
            return match import {
                Some(i) => self.resolve(p, i, set),
                None => Resolution::Binding(p.clone(), None),
            };
        }
        if name == "default" {
            return Resolution::Null;
        }
        let mut found = Resolution::Null;
        let mut unknown = false;
        for p in &e.star {
            match self.resolve(p, name, set) {
                Resolution::Ambiguous => return Resolution::Ambiguous,
                Resolution::Unknown => unknown = true,
                Resolution::Null => {}
                r if found == Resolution::Null => found = r,
                r if r != found => return Resolution::Ambiguous,
                _ => {}
            }
        }
        if unknown { Resolution::Unknown } else { found }
    }

    /// Whether ResolveExport(`m`, `name`) is ambiguous.
    pub(in crate::modules) fn ambiguous(&self, m: &Path, name: &str) -> bool {
        self.resolve(m, name, &mut Vec::new()) == Resolution::Ambiguous
    }

    /// `accum` without the fields whose names are ambiguous in `m`.
    pub(in crate::modules) fn settle(&self, m: &Path, accum: &NsAccum) -> NsAccum {
        let mut kept = NsAccum::new(accum.alias().to_string());
        for (face, local) in accum.fields() {
            if !self.ambiguous(m, face) {
                kept.claim(face, local);
            }
        }
        kept
    }
}

fn entries(path: &Path, section: &[Stmt], dir: &Path, conditions: &[&str]) -> Option<Entries> {
    let target = |source: &str| match is_builtin_module_source(source) {
        true => None,
        false => resolve_path(dir, source, conditions).ok(),
    };
    let mut imports: HashMap<&str, (PathBuf, Option<String>)> = HashMap::new();
    for s in section {
        if let Stmt::ImportDecl {
            default,
            namespace,
            named,
            source,
            type_only: false,
            ..
        } = s
        {
            let p = target(source)?;
            if let Some(d) = default {
                imports.insert(d, (p.clone(), Some("default".to_string())));
            }
            if let Some(n) = namespace {
                imports.insert(n, (p.clone(), None));
            }
            for (orig, alias) in named {
                let local = alias.as_deref().unwrap_or(orig);
                imports.insert(local, (p.clone(), Some(orig.clone())));
            }
        }
    }
    let mut e = Entries {
        local: Vec::new(),
        indirect: Vec::new(),
        star: Vec::new(),
    };
    let own = |name: &str| (name.to_string(), (path.to_path_buf(), name.to_string()));
    for s in section {
        let Stmt::ExportDecl {
            inner,
            named,
            default_expr,
            source,
            star,
            type_only: false,
            ..
        } = s
        else {
            continue;
        };
        match (source, star) {
            (Some(src), Some(ExportStar::All)) => e.star.push(target(src)?),
            (Some(src), Some(ExportStar::AsNamespace(n))) => {
                e.indirect.push((n.clone(), target(src)?, None))
            }
            (Some(src), None) => {
                let p = target(src)?;
                for (orig, alias) in named {
                    let face = alias.clone().unwrap_or_else(|| orig.clone());
                    e.indirect.push((face, p.clone(), Some(orig.clone())));
                }
            }
            (None, _) if default_expr.is_some() => e.local.push(own("default")),
            (None, _) => {
                if let Some(d) = inner {
                    decl_names(d, &mut |n| e.local.push(own(n)));
                }
                for (orig, alias) in named {
                    let face = alias.clone().unwrap_or_else(|| orig.clone());
                    // a re-exported namespace import is a local export of its
                    // own binding, so two of them are two bindings
                    match imports.get(orig.as_str()) {
                        Some((p, Some(import))) => {
                            e.indirect.push((face, p.clone(), Some(import.clone())))
                        }
                        Some((_, None)) | None => {
                            e.local.push((face, (path.to_path_buf(), orig.clone())))
                        }
                    }
                }
            }
        }
    }
    Some(e)
}

/// The value names a declaration binds; a type is erased.
fn decl_names(s: &Stmt, out: &mut dyn FnMut(&str)) {
    match s {
        Stmt::FnDecl { name, .. } | Stmt::ClassDecl { name, .. } | Stmt::LetDecl { name, .. } => {
            out(name)
        }
        Stmt::Multi(list) => list.iter().for_each(|d| decl_names(d, out)),
        _ => {}
    }
}
