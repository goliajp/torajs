//! The package tsc takes a bare specifier's declarations from.
//!
//! tsc looks for declarations of `<name>` from the importing file's
//! directory up: in each `node_modules`, the package `<name>` itself,
//! then `@types/<name>` (`@types/<scope>__<name>` for `@<scope>/<name>`),
//! reading the specifier's subpath in either as declarations only. The
//! package that declares the module need not be the one the runtime
//! resolved. `typesVersions` is not read: a package with it and no
//! `"exports"` declares nothing this reader takes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use torajs_resolve::PackageJson;

use super::tsc_target::{declaration_at, declaration_named, declared_through};
use super::{Lookup, manifest};

/// What one build has read so far: each search's answer, each
/// package's manifest (`Err` for one that does not parse), and of each
/// path asked about, its real path and whether it is a directory. Every
/// importer's search goes up through the same directories.
#[derive(Default)]
pub(in crate::modules) struct Cache {
    /// keyed by where a search starts to read: the importers below one
    /// directory with a `node_modules` and none nearer share one search
    searched: HashMap<(PathBuf, String, String, Option<PathBuf>), Lookup>,
    manifests: HashMap<PathBuf, Option<Result<PackageJson, ()>>>,
    real: HashMap<PathBuf, Option<PathBuf>>,
    dirs: HashMap<PathBuf, bool>,
    /// per package directory and subpath, what [`in_package`] read
    packaged: HashMap<(PathBuf, String), Lookup>,
}

impl Cache {
    /// What tsc reads for `subpath` (`.`, `./x`) of the package `name`,
    /// imported from the directory `from`, which the runtime found in
    /// `dir`.
    pub(super) fn nearest(&mut self, dir: &Path, name: &str, subpath: &str, from: &Path) -> Lookup {
        let Some(from) = self.real(from) else {
            return Lookup::Opaque;
        };
        let start = self.first_modules(&from);
        let key = (dir.into(), name.into(), subpath.into(), start);
        if let Some(l) = self.searched.get(&key) {
            return l.clone();
        }
        let l = self.search(dir, name, subpath, key.3.as_deref());
        self.searched.insert(key, l.clone());
        l
    }

    /// The first directory from `from` up that has a `node_modules` and
    /// is not one: no directory below it changes what the search reads.
    fn first_modules(&mut self, from: &Path) -> Option<PathBuf> {
        let mut ups =
            (from.ancestors()).filter(|d| d.file_name().is_none_or(|n| n != "node_modules"));
        ups.find(|up| self.is_dir(up.join("node_modules")))
            .map(Path::to_path_buf)
    }

    /// The real path of `path`, `None` when it does not resolve.
    pub(super) fn real(&mut self, path: &Path) -> Option<PathBuf> {
        (self.real.entry(path.to_path_buf()))
            .or_insert_with(|| path.canonicalize().ok())
            .clone()
    }

    /// Take `path` as its own real path, without asking the file system.
    pub(in crate::modules) fn known_real(&mut self, path: &Path) {
        if !self.real.contains_key(path) {
            let real = Some(path.to_path_buf());
            self.real.insert(path.to_path_buf(), real);
        }
    }

    fn is_dir(&mut self, path: PathBuf) -> bool {
        *self.dirs.entry(path).or_insert_with_key(|p| p.is_dir())
    }

    /// The search from `from` up, the real directory [`Self::first_modules`]
    /// gives; `None` when there is none.
    fn search(&mut self, dir: &Path, name: &str, subpath: &str, from: Option<&Path>) -> Lookup {
        let Some(from) = from else {
            return Lookup::Opaque;
        };
        let types = match name.strip_prefix('@') {
            Some(scoped) => scoped.replacen('/', "__", 1),
            None => name.to_string(),
        };
        let own = self.real(dir);
        let mut met = false;
        let mut found = Lookup::Missing;
        let ups = (from.ancestors()).filter(|d| d.file_name().is_none_or(|n| n != "node_modules"));
        for up in ups {
            let modules = up.join("node_modules");
            if !self.is_dir(modules.clone()) {
                continue;
            }
            for pkg in [modules.join(name), modules.join("@types").join(&types)] {
                if !self.is_dir(pkg.clone()) {
                    continue;
                }
                met |= self.real(&pkg) == own;
                if found == Lookup::Missing {
                    found = self.in_package(pkg, subpath);
                }
            }
            // nothing further up changes the answer
            if met && found != Lookup::Missing {
                break;
            }
        }
        // a package tsc does not meet from the importer was reached some
        // other way
        if met { found } else { Lookup::Opaque }
    }

    fn in_package(&mut self, pkg: PathBuf, subpath: &str) -> Lookup {
        let key = (pkg, subpath.to_string());
        if let Some(l) = self.packaged.get(&key) {
            return l.clone();
        }
        let l = match self.manifest(&key.0) {
            Some(Err(())) => Lookup::Opaque,
            m => in_package(&key.0, m.and_then(|m| m.ok()), subpath),
        };
        self.packaged.insert(key, l.clone());
        l
    }

    fn manifest(&mut self, dir: &Path) -> Option<Result<&PackageJson, ()>> {
        let m = (self.manifests.entry(dir.to_path_buf())).or_insert_with(|| {
            let parsed = manifest(dir);
            match parsed {
                None if dir.join("package.json").is_file() => Some(Err(())),
                m => m.map(Ok),
            }
        });
        m.as_ref().map(|m| m.as_ref().map_err(|_| ()))
    }
}

/// What tsc reads for `subpath` (`.`, `./x`) of the package in `dir`,
/// whose manifest is `pkg`, as declarations.
fn in_package(dir: &Path, pkg: Option<&PackageJson>, subpath: &str) -> Lookup {
    if let Some(pkg) = pkg {
        if let Some(e) = pkg.exports() {
            return declared_through(dir, e, subpath);
        }
        if (pkg.value().as_object()).is_some_and(|o| o.get("typesVersions").is_some()) {
            return Lookup::Opaque;
        }
    }
    let Some(rest) = subpath.strip_prefix("./") else {
        let fields = pkg.into_iter().flat_map(|p| [p.types(), p.main()]);
        for field in fields.flatten() {
            match file_or_dir(dir, field) {
                Lookup::Missing => {}
                l => return l,
            }
        }
        return declaration_named(&dir.join("index"));
    };
    file_or_dir(dir, rest)
}

/// What tsc reads for the path `rel` in the package in `dir`: the file
/// it names, else the directory's own `"types"`, else its index.
fn file_or_dir(dir: &Path, rel: &str) -> Lookup {
    let path = dir.join(rel);
    match declaration_named(&path) {
        Lookup::Missing if path.is_dir() => {}
        l => return l,
    }
    let types = manifest(&path)
        .and_then(|m| Some(declaration_at(&path.join(m.types()?))))
        .unwrap_or(Lookup::Missing);
    match types {
        Lookup::Missing => declaration_named(&path.join("index")),
        l => l,
    }
}

#[cfg(test)]
#[path = "nearest_tests.rs"]
mod tests;
