//! Which file declares a JavaScript module, as tsc reads it under
//! `moduleResolution: bundler` for each specifier that names the
//! module: a path specifier reads the sibling `.d.ts` / `.d.mts` /
//! `.d.cts`, whatever a package's manifest says; a bare one the first
//! file tsc finds from the importer's directory up (`nearest`).

use std::path::{Path, PathBuf};

use torajs_resolve::PackageJson;

mod nearest;
mod tsc_target;

/// What tsc reads for a module's types.
#[derive(Debug, PartialEq)]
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
}

/// What the specifiers `asked`, written in the directory `from`, read
/// for the JavaScript module `js` they resolved to.
pub(in crate::modules) fn declaration_for(js: &Path, from: &Path, asked: &[String]) -> Reading {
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
            .map(|s| canonical(lookup(js, from, s)))
            .collect()
    };
    let file = read.iter().find_map(|l| match l {
        Lookup::Found(p) => Some(p.clone()),
        Lookup::Opaque | Lookup::Missing => None,
    });
    let one = read.windows(2).all(|w| w[0] == w[1]);
    Reading { file, one }
}

fn lookup(js: &Path, from: &Path, specifier: &str) -> Lookup {
    let Some(ext) = (js.extension().and_then(|e| e.to_str())).and_then(|e| match e {
        "js" => Some("d.ts"),
        "mjs" => Some("d.mts"),
        "cjs" => Some("d.cts"),
        _ => None,
    }) else {
        return Lookup::Missing;
    };
    let sibling = || match js.with_extension(ext) {
        p if p.is_file() => Lookup::Found(p),
        _ => Lookup::Missing,
    };
    if specifier.starts_with('.') || specifier.starts_with('/') {
        // a path: tsc reads beside the file, whatever a package's
        // manifest says
        return sibling();
    }
    if specifier.starts_with('#') {
        return Lookup::Opaque;
    }
    let Some(dir) = (js.ancestors().skip(1)).find(|d| package_root(d)) else {
        // a bare specifier a `tsconfig.json` maps to a path
        return sibling();
    };
    match bare(specifier) {
        Some((name, subpath)) => nearest::nearest(dir, &name, &subpath, from),
        None => Lookup::Opaque,
    }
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
