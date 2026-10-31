//! Which file declares a JavaScript module.

use std::path::{Path, PathBuf};

use torajs_resolve::json::Value;
use torajs_resolve::{PackageJson, Resolver};

/// The declaration file of the JavaScript module `js`, if it has one.
pub(in crate::modules) fn declaration_for(js: &Path) -> Option<PathBuf> {
    let ext = match js.extension()?.to_str()? {
        "js" => "d.ts",
        "mjs" => "d.mts",
        "cjs" => "d.cts",
        _ => return None,
    };
    let sibling = || Some(js.with_extension(ext)).filter(|p| p.is_file());
    let Some((dir, pkg)) = package(js) else {
        return sibling();
    };
    // tsc reads the file a `types` condition names, or the one
    // `typesVersions` maps a path to, neither resolved here; the
    // sibling may be another file
    let versioned = (pkg.value().as_object()).is_some_and(|o| o.get("typesVersions").is_some());
    if versioned || pkg.exports().is_some_and(names_types) {
        return None;
    }
    package_types(js, dir, &pkg).or_else(sibling)
}

/// The package `js` belongs to, with its manifest: the one a bare
/// specifier names (right below `node_modules`, or a scope in it) when
/// `js` sits in one, else the nearest directory with a `package.json`.
fn package(js: &Path) -> Option<(&Path, PackageJson)> {
    let dirs: Vec<&Path> = (js.ancestors().skip(1))
        .take_while(|d| d.file_name().is_none_or(|n| n != "node_modules"))
        .filter(|d| d.join("package.json").is_file())
        .collect();
    let dir = *dirs.iter().find(|d| package_root(d)).or(dirs.first())?;
    let text = std::fs::read_to_string(dir.join("package.json")).ok()?;
    Some((dir, PackageJson::parse(&text).ok()?))
}

fn package_root(dir: &Path) -> bool {
    fn name(d: Option<&Path>) -> Option<&str> {
        d?.file_name()?.to_str()
    }
    let up = dir.parent();
    name(up) == Some("node_modules")
        || (name(up).is_some_and(|n| n.starts_with('@'))
            && name(up.and_then(Path::parent)) == Some("node_modules"))
}

/// Whether the `"exports"` value `v` has a `types` condition.
fn names_types(v: &Value) -> bool {
    match v {
        Value::Object(o) => o
            .iter()
            .any(|(k, v)| k.as_str() == Some("types") || names_types(v)),
        Value::Array(vs) => vs.iter().any(names_types),
        _ => false,
    }
}

/// The `"types"` of the package `pkg` in `dir`, when `js` is its main
/// entry, the package has no `"exports"` and the file exists.
fn package_types(js: &Path, dir: &Path, pkg: &PackageJson) -> Option<PathBuf> {
    let types = pkg.types()?;
    if pkg.exports().is_some() {
        return None;
    }
    let fs = crate::modules::resolve_path::HostFs;
    let main = Resolver::new(&fs, &[]).load_path(&format!("{}/", dir.to_str()?))?;
    let same = Path::new(&main).canonicalize().ok()? == js.canonicalize().ok()?;
    same.then(|| dir.join(types)).filter(|p| p.is_file())
}

#[cfg(test)]
#[path = "locate_tests.rs"]
mod tests;
