//! Which file declares a JavaScript module.

use std::path::{Path, PathBuf};

use torajs_resolve::{PackageJson, Resolver};

/// The declaration file of the JavaScript module `js`, if it has one.
pub(in crate::modules) fn declaration_for(js: &Path) -> Option<PathBuf> {
    let ext = match js.extension()?.to_str()? {
        "js" => "d.ts",
        "mjs" => "d.mts",
        "cjs" => "d.cts",
        _ => return None,
    };
    package_types(js).or_else(|| Some(js.with_extension(ext)).filter(|p| p.is_file()))
}

/// The `"types"` of the nearest package, when `js` is its main entry
/// and the package has no `"exports"`.
fn package_types(js: &Path) -> Option<PathBuf> {
    let dir = js
        .ancestors()
        .skip(1)
        .find(|d| d.join("package.json").is_file())?;
    let text = std::fs::read_to_string(dir.join("package.json")).ok()?;
    let pkg = PackageJson::parse(&text).ok()?;
    let types = pkg.types()?;
    if pkg.exports().is_some() {
        return None;
    }
    let fs = crate::modules::resolve_path::HostFs;
    let main = Resolver::new(&fs, &[]).load_path(&format!("{}/", dir.to_str()?))?;
    let same = Path::new(&main).canonicalize().ok()? == js.canonicalize().ok()?;
    same.then(|| dir.join(types))
}
