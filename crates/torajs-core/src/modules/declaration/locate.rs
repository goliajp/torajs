//! Which file declares a JavaScript module, as tsc reads it under
//! `moduleResolution: bundler` for each specifier that names the
//! module: a path specifier reads beside the file (TypeScript source of
//! the same stem first, then the sibling `.d.ts` / `.d.mts` / `.d.cts`),
//! whatever a package's manifest says, and so does a specifier a
//! `tsconfig.json` maps to the file by its name without the extension;
//! one mapped to a directory reads its manifest's `typings` / `types`,
//! never its `"exports"`; a `#` one what its package's `"imports"` map
//! it to; any other bare one the first file tsc finds from the
//! importer's directory up (`nearest`).

use std::path::{Path, PathBuf};

use torajs_resolve::PackageJson;

use crate::modules::tsconfig::{self, Via};

mod nearest;
mod tsc_target;
pub(in crate::modules) use nearest::Cache;

/// What tsc reads for a module's types.
#[derive(Debug, Clone, PartialEq)]
enum Lookup {
    /// this declaration file
    Found(PathBuf),
    /// a file this reader does not take the types from: TypeScript
    /// source, or one only tsc's own version or `typesVersions` names
    Opaque,
    /// none
    Missing,
}

/// What the specifiers an importer names a module by read.
#[derive(Debug, PartialEq)]
pub(in crate::modules) struct Reading {
    /// the first declaration file one of them reads
    pub(in crate::modules) file: Option<PathBuf>,
    /// whether they all read one thing
    pub(in crate::modules) one: bool,
    /// what each of them that reads anything reads: a declaration file,
    /// or `None` for one this reader does not take the types from
    pub(in crate::modules) each: Vec<Option<PathBuf>>,
}

/// What the specifiers `asked`, written in the directory `from`, read
/// for the JavaScript module `js` they resolved to. A specifier that
/// reads no declaration gives its importer the module untyped and
/// leaves the module's declaration to the others.
pub(in crate::modules) fn declaration_for(
    js: &Path,
    from: &Path,
    asked: &[String],
    cache: &mut Cache,
) -> Reading {
    let read: Vec<Lookup> = if asked.is_empty() {
        // a module reached without a specifier this reader saw
        vec![Lookup::Opaque]
    } else {
        // one file reached through two links is one file
        let canonical = |l| match l {
            Lookup::Found(p) => p.canonicalize().map_or(Lookup::Opaque, Lookup::Found),
            l => l,
        };
        asked
            .iter()
            .map(|s| canonical(lookup(js, from, s, cache)))
            .filter(|l| *l != Lookup::Missing)
            .collect()
    };
    let each: Vec<Option<PathBuf>> = (read.iter())
        .map(|l| match l {
            Lookup::Found(p) => Some(p.clone()),
            Lookup::Opaque | Lookup::Missing => None,
        })
        .collect();
    let file = each.iter().flatten().next().cloned();
    let one = read.windows(2).all(|w| w[0] == w[1]);
    Reading { file, one, each }
}

fn lookup(js: &Path, from: &Path, specifier: &str, cache: &mut Cache) -> Lookup {
    let ext = js.extension().and_then(|e| e.to_str());
    if !matches!(ext, Some("js" | "mjs" | "cjs")) {
        return Lookup::Missing;
    }
    if specifier.starts_with('.') || specifier.starts_with('/') {
        // a path: tsc reads beside the file, whatever a package's
        // manifest says, TypeScript source of the same stem before the
        // declaration (`./lib.js` beside `lib.ts` reads `lib.ts`)
        return tsc_target::declaration_at(js);
    }
    if specifier.starts_with('#') {
        return imported(js, from, specifier, cache);
    }
    if let Ok(Some(m)) = tsconfig::mapped(from, specifier)
        && Path::new(&m.file).canonicalize().is_ok_and(|f| f == js)
    {
        return match &m.via {
            Via::File => tsc_target::declaration_at(js),
            Via::Dir(dir) => in_directory(dir),
            Via::Spelled | Via::Other => Lookup::Opaque,
        };
    }
    // the package the runtime found the file in: right below
    // `node_modules`, else (reached through a link, or a `tsconfig.json`
    // path) the nearest directory with a manifest; its manifest declares
    // the module only when tsc meets the package from the importer
    let in_modules = (js.ancestors().skip(1)).find(|d| package_root(d));
    let manifested = || (js.ancestors().skip(1)).find(|d| d.join("package.json").is_file());
    let Some(dir) = in_modules.or_else(manifested) else {
        return Lookup::Opaque;
    };
    match bare(specifier) {
        Some((name, subpath)) => cache.nearest(dir, &name, &subpath, from),
        None => Lookup::Opaque,
    }
}

/// What tsc reads for the `"imports"` specifier `specifier` written in
/// the directory `from`: the target the importer's package maps it to,
/// read as an `"exports"` target is; a target naming a package is read
/// as that bare specifier from the package's directory.
fn imported(js: &Path, from: &Path, specifier: &str, cache: &mut Cache) -> Lookup {
    let scope = (from.ancestors())
        .take_while(|d| d.file_name().is_none_or(|n| n != "node_modules"))
        .find(|d| d.join("package.json").is_file());
    let Some((dir, imports)) = scope.and_then(|d| Some((d, manifest(d)?.imports()?.clone())))
    else {
        return Lookup::Opaque;
    };
    match tsc_target::declared_imported(dir, &imports, specifier) {
        Ok(l) => l,
        Err(bare) if bare.starts_with('#') => Lookup::Opaque,
        Err(bare) => lookup(js, dir, &bare, cache),
    }
}

/// What tsc reads for a `tsconfig.json` mapping to the directory
/// `dir`: the name as a file, else its manifest's `typings`, `types`
/// or `main`, else its index. tsc does not read the `"exports"` of a
/// directory reached this way.
fn in_directory(dir: &Path) -> Lookup {
    let named = tsc_target::declaration_named(dir);
    if named != Lookup::Missing {
        return named;
    }
    if dir.join("package.json").is_file() {
        let Some(pkg) = manifest(dir) else {
            return Lookup::Opaque;
        };
        let field = |k: &str| pkg.value().as_object()?.get(k);
        if field("typesVersions").is_some() {
            return Lookup::Opaque;
        }
        let typings = field("typings").and_then(|v| v.as_str()).or(pkg.types());
        if let Some(t) = typings {
            // tsc goes on past a missing file in ways not followed here
            return match tsc_target::declaration_at(&dir.join(t)) {
                Lookup::Missing => Lookup::Opaque,
                l => l,
            };
        }
        if let Some(main) = pkg.main() {
            let main = dir.join(main);
            match tsc_target::declaration_named(&main) {
                Lookup::Missing if main.is_dir() => return Lookup::Opaque,
                Lookup::Missing => {}
                l => return l,
            }
        }
    }
    tsc_target::declaration_named(&dir.join("index"))
}

/// The package a bare specifier names and its subpath (`.`, `./x`).
fn bare(specifier: &str) -> Option<(String, String)> {
    let mut parts = specifier.splitn(if specifier.starts_with('@') { 3 } else { 2 }, '/');
    let mut name = parts.next()?.to_string();
    if name.starts_with('@') {
        name = format!("{name}/{}", parts.next().filter(|n| !n.is_empty())?);
    }
    let subpath = parts
        .next()
        .map_or_else(|| ".".to_string(), |s| format!("./{s}"));
    Some((name, subpath))
}

/// Whether `dir` is a package a bare specifier names: right below
/// `node_modules`, or a scope in it.
fn package_root(dir: &Path) -> bool {
    fn name(d: Option<&Path>) -> Option<&str> {
        d?.file_name()?.to_str()
    }
    let up = dir.parent();
    name(up) == Some("node_modules")
        || (name(up).is_some_and(|n| n.starts_with('@'))
            && name(up.and_then(Path::parent)) == Some("node_modules"))
}

/// The `package.json` of the directory `dir`.
fn manifest(dir: &Path) -> Option<PackageJson> {
    let text = std::fs::read_to_string(dir.join("package.json")).ok()?;
    PackageJson::parse(&text).ok()
}

#[cfg(test)]
#[path = "locate_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "locate/mapped_tests.rs"]
mod mapped_tests;

#[cfg(test)]
#[path = "locate/imports_tests.rs"]
mod imports_tests;
