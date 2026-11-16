//! The declaration file each JavaScript module is read with.
//!
//! tsc finds a declaration per specifier, from the importing file's
//! directory, so two imports of one module can read it with different
//! files. The module's faces hold every call through it alike, so a
//! module read apart has them only when every file it is read with
//! gives the same ones. Only a TypeScript importer's specifiers
//! that read a declaration count: tsc reads none for a JavaScript
//! importer, and one that reads none leaves the module untyped for that
//! importer alone. Its type declarations come from the first file
//! found while the walk goes on; once it is done, a module read apart
//! keeps only those every file it is read with declares alike
//! (`retract_types`), so no importer takes a type from a file tsc does
//! not read for it.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::ast::Stmt;

use super::locate::Cache;
use super::read::{Files, Read, Types};
use super::{asked, declaration_for, is_javascript};

/// A module's declaration file, what it says, and whether its faces
/// hold calls.
pub(in crate::modules) struct Declaration<'a> {
    pub(in crate::modules) file: &'a Path,
    pub(in crate::modules) faces: bool,
    pub(in crate::modules) read: &'a Read,
}

#[derive(Default)]
pub(in crate::modules) struct Chosen {
    /// each module's readings so far, in the order first read: a
    /// declaration file, or `None` for one this reader does not take the
    /// types from
    by_module: HashMap<PathBuf, Vec<Option<PathBuf>>>,
    /// the modules read apart
    split: HashSet<PathBuf>,
    /// the modules read apart whose files do not give the same faces
    unlike: HashSet<PathBuf>,
    /// per module and importer directory, how many specifiers its last
    /// reading read
    read: HashMap<(PathBuf, PathBuf), usize>,
    cache: Cache,
    files: Files,
}

impl Chosen {
    /// Read the declaration of the module `js` for its imports in the
    /// directory `from`; true when this reads it with a file whose faces
    /// differ from before. A directory is read again once an import
    /// there names the module by a specifier its last reading did not
    /// have. `real` says `from` is its own real path.
    pub(in crate::modules) fn note(&mut self, js: &Path, from: &Path, real: bool) -> bool {
        if !is_javascript(js) {
            return false;
        }
        let asked = asked::of(js, from);
        let key = (js.to_path_buf(), from.to_path_buf());
        if self.read.insert(key, asked.len()) == Some(asked.len()) {
            return false;
        }
        if real {
            self.cache.known_real(from);
        }
        let reading = declaration_for(js, from, &asked, &mut self.cache);
        let all = self.by_module.entry(js.to_path_buf()).or_default();
        let before = all.len();
        for f in reading.each {
            if !all.contains(&f) {
                all.push(f);
            }
        }
        if let Some(first) = all.iter().flatten().next() {
            self.files.get(first);
        }
        if reading.one && all.len() == 1 {
            return false;
        }
        // the files compared before are alike, or the module is unlike
        // already: only the ones new here are compared
        let since = if self.split.insert(js.to_path_buf()) {
            0
        } else {
            before
        };
        !self.unlike.contains(js)
            && !same_faces(&mut self.files, all, since)
            && self.unlike.insert(js.to_path_buf())
    }

    /// The declaration file of the module `js`: the first one found,
    /// when it reads.
    pub(in crate::modules) fn file(&self, js: &Path) -> Option<Declaration<'_>> {
        let first = self.by_module.get(js)?.iter().flatten().next()?;
        Some(Declaration {
            file: first,
            faces: !self.unlike.contains(js),
            read: self.files.cached(first)?,
        })
    }

    /// Take out of each module read apart (`injected`, by module) the
    /// type declarations its first file gave it that [`kept_types`]
    /// does not keep. A JavaScript module declares no type itself, so
    /// every type declaration injected for one came from that file.
    pub(in crate::modules) fn retract_types(&mut self, injected: &mut HashMap<PathBuf, Vec<Stmt>>) {
        for js in &self.split {
            let Some(stmts) = injected.get_mut(js) else {
                continue;
            };
            let files = self.by_module.get(js).map_or(&[][..], Vec::as_slice);
            let read: Vec<Option<Rc<Read>>> = (files.iter())
                .map(|f| f.as_deref().and_then(|f| self.files.get(f)))
                .collect();
            let kept = kept_types(&read);
            // a type renamed apart from a value of its name no longer
            // matches the name its files declare, and goes even when
            // they agree: that only leaves an importer naming it an
            // unknown type, never a type read from the wrong file
            stmts.retain(|s| match s {
                Stmt::TypeDecl { name, .. } => kept.contains(name),
                _ => true,
            });
        }
    }
}

/// Whether the declaration files `all` from the index `since` on give
/// the same faces as the first: each is a file, and they read to the
/// same faces, or all to none this reader understands. Faces name only
/// primitive types, so their text is what they mean.
fn same_faces(files: &mut Files, all: &[Option<PathBuf>], since: usize) -> bool {
    let mut read = |f: &Option<PathBuf>| f.as_deref().and_then(|f| files.get(f));
    let Some(first) = all.first() else {
        return true;
    };
    let Some(first) = read(first) else {
        return false;
    };
    (all[since..].iter())
        .all(|f| read(f).is_some_and(|r| Rc::ptr_eq(&r, &first) || r.faces == first.faces))
}

/// The type names that the declaration files `files` all declare
/// alike: none when one of them is no file or not read in full; and a
/// type that names one they do not all declare alike is not kept
/// either, as it would read that name elsewhere.
///
/// Alike is the text of the names a declaration refers to, not what
/// they resolve to. That holds because a type a declaration file
/// imports from another file is never injected: were it injected, the
/// files it is imported from would have to be compared as well. The
/// parser drops `readonly`, so two declarations apart only in it read
/// alike, as they do everywhere else in this build.
fn kept_types(files: &[Option<Rc<Read>>]) -> HashSet<String> {
    let mut each: Vec<&Types> = Vec::new();
    for f in files {
        let Some(types) = f.as_deref().and_then(|r| r.types.as_ref()) else {
            return HashSet::new();
        };
        each.push(types);
    }
    let Some((first, rest)) = each.split_first() else {
        return HashSet::new();
    };
    let named: HashSet<&String> = each.iter().flat_map(|m| m.keys()).collect();
    let mut kept: HashSet<String> = (first.iter())
        .filter(|(n, d)| rest.iter().all(|m| m.get(*n) == Some(d)))
        .map(|(n, _)| n.clone())
        .collect();
    loop {
        let before = kept.len();
        let dropped: HashSet<&str> = (named.iter())
            .filter(|n| !kept.contains(n.as_str()))
            .map(|n| n.as_str())
            .collect();
        kept.retain(|n| !first[n].1.iter().any(|ann| names_any(ann, &dropped)));
        if kept.len() == before {
            return kept;
        }
    }
}

/// Whether the annotation `ann` names one of `names`.
fn names_any(ann: &str, names: &HashSet<&str>) -> bool {
    (ann.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$' || c == '%')))
        .any(|w| names.contains(w))
}
