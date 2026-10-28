//! Which file a relative or absolute import specifier names: the path
//! join, Bun's extension and `index` probing order, and the extensions
//! tr compiles.

use std::path::{Component, Path, PathBuf};
use torajs_resolve::{Specifier, resolve_file};

/// Resolve a relative or absolute import specifier against the
/// importer's directory, probing extensions and `index` files in Bun's
/// order ([`resolve_file`]: `./a.b` finds `a.b.ts`, `./x.js` finds
/// `x.ts`, `./d` finds `d/index.ts`). Always canonicalizes — the
/// canonical form is the visited-set key, so two different relative
/// spellings of the same file resolve to the same node and the cycle
/// check fires once.
///
/// The file found is the answer even when tr cannot compile it: a
/// `.tsx` beside a `.ts` of the same stem is an error naming the
/// `.tsx`, not a silent fall-through to the `.ts`.
pub(super) fn resolve_path(base_dir: &Path, source: &str) -> Result<PathBuf, String> {
    find_module_file(base_dir, source)?.ok_or_else(|| {
        format!(
            "import path not found: {source} (resolved against {})",
            base_dir.display()
        )
    })
}

/// [`resolve_path`] with "no file at any probed path" as `Ok(None)`,
/// apart from the specifiers that name a file tr cannot load.
pub(super) fn find_module_file(base_dir: &Path, source: &str) -> Result<Option<PathBuf>, String> {
    let mut joined: PathBuf = match Specifier::parse(source) {
        Ok(Specifier::Relative(rel)) => lexical(&base_dir.join(rel)),
        Ok(Specifier::Absolute(abs)) => lexical(Path::new(abs)),
        Ok(Specifier::Builtin(name)) => {
            return Err(format!(
                "import {source}: built-in module node:{name} is not supported yet"
            ));
        }
        Ok(Specifier::Hash(_) | Specifier::Url(_) | Specifier::Bare { .. }) => {
            return Err(format!(
                "import {source}: only relative and absolute specifiers resolve to files; \
                 node_modules packages, tsconfig `paths`, `#` imports and URLs are not supported yet"
            ));
        }
        Err(e) => return Err(format!("import {source}: {e}")),
    };
    // normalizing drops what says the specifier names a directory: a
    // trailing `/`, or a last segment of `.` / `..`
    if matches!(source.rsplit('/').next(), Some("" | "." | "..")) {
        joined.push("");
    }
    let joined = joined
        .to_str()
        .ok_or_else(|| format!("import {source}: {} is not UTF-8", joined.display()))?;
    let Some(found) = resolve_file(joined, |p| Path::new(p).is_file()) else {
        return Ok(None);
    };
    let found = PathBuf::from(found);
    if let Some(ext) = uncompiled_extension(&found) {
        return Err(format!(
            "import {source}: {} is a .{ext} file; tr does not load .{ext} modules yet \
             (it compiles .ts, .mts, .js and .mjs)",
            found.display()
        ));
    }
    found
        .canonicalize()
        .map(Some)
        .map_err(|e| format!("canonicalize {}: {e}", found.display()))
}

/// `path` with `.` segments dropped and each `..` taking off the
/// segment before it, without asking the file system (Bun and Node
/// join specifiers this way: `./a/../b` needs no directory `a`).
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir
                if matches!(out.components().next_back(), Some(Component::Normal(_))) =>
            {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// The extension of a resolved file tr does not compile as an ES
/// module. Bun loads `.tsx` / `.jsx` as JSX, `.cts` / `.cjs` as
/// CommonJS, `.json` and `.txt` as data; tr parses none of those
/// forms yet, and parsing them as TypeScript would be silently wrong
/// (`<a>b</a>/g` is a cast compared with a regex there, a JSX element
/// divided by `g` in a `.tsx`). An extensionless file is JavaScript to
/// Bun as well.
fn uncompiled_extension(path: &Path) -> Option<&str> {
    let ext = path.extension()?.to_str()?;
    (!matches!(ext, "ts" | "mts" | "js" | "mjs")).then_some(ext)
}

#[cfg(test)]
#[path = "resolve_path_tests.rs"]
mod tests;
