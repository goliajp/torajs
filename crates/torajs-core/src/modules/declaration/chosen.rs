//! The declaration file each JavaScript module is read with.
//!
//! tsc finds a declaration per specifier, from the importing file's
//! directory, so two imports of one module can read it with different
//! files. The module's faces hold every call through it alike, so a
//! module read apart has none; its type declarations still come from
//! the first file found, as an importer that names one of its types
//! reads it there.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::{asked, declaration_for, is_javascript};

/// A module's declaration file, and whether its faces hold calls.
pub(in crate::modules) struct Declaration<'a> {
    pub(in crate::modules) file: &'a Path,
    pub(in crate::modules) faces: bool,
}

#[derive(Default)]
pub(in crate::modules) struct Chosen {
    /// each module's reading so far: the first file found, if any
    by_module: HashMap<PathBuf, Option<PathBuf>>,
    /// the modules read apart
    split: HashSet<PathBuf>,
    /// each module and importer directory already read
    read: HashSet<(PathBuf, PathBuf)>,
}

impl Chosen {
    /// Read the declaration of the module `js` for its imports in the
    /// directory `from`; true when this reads it apart from before.
    pub(in crate::modules) fn note(&mut self, js: &Path, from: &Path) -> bool {
        if !is_javascript(js) || !self.read.insert((js.to_path_buf(), from.to_path_buf())) {
            return false;
        }
        let reading = declaration_for(js, from, &asked::of(js, from));
        let before = self.by_module.get(js);
        let apart = !reading.one || before.is_some_and(|f| *f != reading.file);
        let first = self.by_module.entry(js.to_path_buf()).or_default();
        if first.is_none() {
            *first = reading.file;
        }
        apart && self.split.insert(js.to_path_buf())
    }

    /// The declaration file of the module `js`.
    pub(in crate::modules) fn file(&self, js: &Path) -> Option<Declaration<'_>> {
        Some(Declaration {
            file: self.by_module.get(js)?.as_deref()?,
            faces: !self.split.contains(js),
        })
    }
}
