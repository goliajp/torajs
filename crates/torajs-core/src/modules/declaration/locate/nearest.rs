//! The package tsc takes a bare specifier's declarations from.
//!
//! tsc looks for declarations of `<name>` from the importing file's
//! directory up: in each `node_modules`, the package `<name>` itself,
//! then `@types/<name>` (`@types/<scope>__<name>` for `@<scope>/<name>`),
//! reading the specifier's subpath in either as declarations only. The
//! package that declares the module need not be the one the runtime
//! resolved. `typesVersions` is not read: a package with it and no
//! `"exports"` declares nothing this reader takes.

use std::path::Path;

use torajs_resolve::PackageJson;

use super::tsc_target::{declaration_at, declaration_named, declared_through};
use super::{Lookup, manifest};

/// What tsc reads for `subpath` (`.`, `./x`) of the package `name`,
/// imported from the directory `from`, which the runtime found in
/// `dir`.
pub(super) fn nearest(dir: &Path, name: &str, subpath: &str, from: &Path) -> Lookup {
    let Ok(from) = from.canonicalize() else {
        return Lookup::Opaque;
    };
    let types = match name.strip_prefix('@') {
        Some(scoped) => scoped.replacen('/', "__", 1),
        None => name.to_string(),
    };
    let own = dir.canonicalize().ok();
    let mut met = false;
    let mut found = Lookup::Missing;
    let ups = (from.ancestors()).filter(|d| d.file_name().is_none_or(|n| n != "node_modules"));
    for up in ups {
        let modules = up.join("node_modules");
        for pkg in [modules.join(name), modules.join("@types").join(&types)] {
            if !pkg.is_dir() {
                continue;
            }
            met |= pkg.canonicalize().ok() == own;
            if found == Lookup::Missing {
                found = match manifest(&pkg) {
                    None if pkg.join("package.json").is_file() => Lookup::Opaque,
                    m => in_package(&pkg, m.as_ref(), subpath),
                };
            }
        }
    }
    // a package tsc does not meet from the importer was reached some
    // other way
    if met { found } else { Lookup::Opaque }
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
