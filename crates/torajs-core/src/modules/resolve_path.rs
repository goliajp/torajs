//! Which file an import specifier names: the path join for relative
//! and absolute specifiers, `node_modules` packages and `#` imports
//! through `torajs-resolve` over the real file system, and the
//! extensions tr compiles.

use std::path::{Component, Path, PathBuf};
use torajs_resolve::{FileSystem, Module, ResolveError, Resolver, Specifier};

/// The `exports` / `imports` conditions a package entry is matched
/// against, besides `default`, when the command line names no others
/// (`--conditions` adds to these); a conditions object is tried in its
/// own key order, so the order here does not matter. tr keys on its own
/// name, and on `node`, `import` and `module-sync` as Node 26 and
/// Deno 2.9 do (Node's packages documentation, "Conditional exports":
/// `module-sync` matches whether the package is loaded through
/// `import`, `import()` or `require()`). `bun` is not matched: a
/// package's bun-only branch targets the Bun runtime, so tr takes the
/// package's other branches, ending at `default`.
pub const DEFAULT_CONDITIONS: &[&str] = &["torajs", "node", "import", "module-sync"];

/// The file system as the build host sees it; symbolic links are
/// followed (the found file is canonicalized after).
pub(super) struct HostFs;

impl FileSystem for HostFs {
    fn is_file(&self, path: &str) -> bool {
        Path::new(path).is_file()
    }

    fn is_dir(&self, path: &str) -> bool {
        Path::new(path).is_dir()
    }

    fn read_file(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }
}

/// Resolve an import specifier against the importer's directory: one
/// that is neither relative nor a builtin first through the nearest
/// `tsconfig.json`'s `paths` ([`super::tsconfig`]), then a
/// relative or absolute one probing extensions, `package.json` `"main"`
/// and `index` files in Bun's order ([`Resolver::load_path`]: `./a.b`
/// finds `a.b.ts`, `./x.js` finds `x.ts`, `./d` finds `d/index.ts`),
/// a package through `node_modules` and `"exports"`, a `#` one
/// through the enclosing package's `"imports"`. Always canonicalizes — the
/// canonical form is the visited-set key, so two different relative
/// spellings of the same file resolve to the same node and the cycle
/// check fires once.
///
/// `conditions` are the ones a package's `exports` / `imports` entry is
/// matched against ([`DEFAULT_CONDITIONS`] and any the command line
/// added).
///
/// The file found is the answer even when tr cannot compile it: a
/// `.cts` found first is an error naming the `.cts`, not a silent
/// fall-through to a later candidate.
pub(super) fn resolve_path(
    base_dir: &Path,
    source: &str,
    conditions: &[&str],
) -> Result<PathBuf, String> {
    find_module_file(base_dir, source, conditions)?.ok_or_else(|| {
        format!(
            "import path not found: {} (resolved against {})",
            super::load_text::request(source).unwrap_or(source),
            base_dir.display()
        )
    })
}

/// [`resolve_path`] with "no file at any probed path" as `Ok(None)`,
/// apart from the specifiers that name a file tr cannot load. A file
/// found is recorded with the specifier (`declaration::asked`).
pub(super) fn find_module_file(
    base_dir: &Path,
    source: &str,
    conditions: &[&str],
) -> Result<Option<PathBuf>, String> {
    let found = find(base_dir, source, conditions, false);
    if let Ok(Some(file)) = &found {
        super::declaration::asked::note(base_dir, source, file);
    }
    found
}

/// The file an import specifier written in a module in `base_dir`
/// names, found as a build finds it ([`resolve_path`]), with "no file"
/// as `Ok(None)` and nothing recorded: for a reader of the module
/// graph that does not compile it.
pub fn find_import(
    base_dir: &Path,
    source: &str,
    conditions: &[&str],
) -> Result<Option<PathBuf>, String> {
    find(base_dir, source, conditions, false)
}

/// The file a literal `require` names: a CommonJS file loads, and a
/// package entry matches `require` where an import matches `import`
/// (Node's packages documentation, "Conditional exports"). A built-in
/// module, named directly or reached through a package's `imports` or
/// `paths`, is refused: tr builds the built-in modules it implements as
/// ES modules only. A specifier that names no file is `Ok(None)`: the
/// require throws where it is called.
pub(super) fn resolve_require(
    base_dir: &Path,
    source: &str,
    conditions: &[&str],
) -> Result<Option<PathBuf>, String> {
    let refused = || format!("require {source}: require of a built-in module is not supported yet");
    let named = matches!(Specifier::parse(source), Ok(Specifier::Builtin(_)));
    if named || source.starts_with("node:") {
        return Err(refused());
    }
    let conditions: Vec<&str> = (conditions.iter())
        .map(|&c| if c == "import" { "require" } else { c })
        .collect();
    let Some(found) = find(base_dir, source, &conditions, true)? else {
        return Ok(None);
    };
    if found.to_str().is_some_and(|p| p.starts_with("node:")) {
        return Err(refused());
    }
    Ok(Some(found))
}

fn find(
    base_dir: &Path,
    source: &str,
    conditions: &[&str],
    require: bool,
) -> Result<Option<PathBuf>, String> {
    match super::load_text::request_kind(source) {
        Some((kind, inner)) => Ok(find_file(base_dir, inner, conditions, true, require)?
            .map(|file| super::load_text::module_path(kind, file))),
        None => find_file(base_dir, source, conditions, false, require),
    }
}

/// The file `source` names; `text` when it is read as a text or bytes
/// module, which any file can be and a built-in module cannot; `require` when a
/// literal `require` names it.
fn find_file(
    base_dir: &Path,
    source: &str,
    conditions: &[&str],
    text: bool,
    require: bool,
) -> Result<Option<PathBuf>, String> {
    let no_text = || format!("import {source}: a built-in module has no text");
    let builtin_path = |name: &str| match text {
        true => Err(no_text()),
        false => builtin(source, name),
    };
    if let Some(path) = super::load_builtin::internal_module_path(base_dir, source) {
        return if text { Err(no_text()) } else { Ok(Some(path)) };
    }
    let resolver = Resolver::new(&HostFs, conditions);
    let spec = Specifier::parse(source);
    // Bun maps every specifier but a relative one or a builtin through
    // `paths`, before `node_modules` and `#` imports
    if !matches!(spec, Ok(Specifier::Relative(_) | Specifier::Builtin(_)))
        && let Some(found) = super::tsconfig::mapped(base_dir, source)?
    {
        return compiled(source, PathBuf::from(&found.file), text, require).map(Some);
    }
    let mut joined: PathBuf = match spec {
        Ok(Specifier::Relative(rel)) => lexical(&base_dir.join(rel)),
        Ok(Specifier::Absolute(abs)) => lexical(Path::new(abs)),
        Ok(Specifier::Builtin(name)) => return builtin_path(name).map(Some),
        Ok(Specifier::Url(_)) => {
            return Err(format!(
                "import {source}: URL specifiers are not supported yet"
            ));
        }
        Ok(spec @ (Specifier::Hash(_) | Specifier::Bare { .. })) => {
            let from = utf8(base_dir, source)?;
            let found = if matches!(spec, Specifier::Hash(_)) {
                resolver.resolve_hash(source, from)
            } else {
                resolver.resolve_package(source, from)
            };
            return match found {
                Ok(Module::File(file)) => {
                    compiled(source, PathBuf::from(file), text, require).map(Some)
                }
                Ok(Module::Builtin(name)) => builtin_path(&name).map(Some),
                Ok(other) => Err(format!(
                    "import {source}: resolved to {other:?}, not supported yet"
                )),
                Err(ResolveError::ModuleNotFound { .. }) => Ok(None),
                Err(e) => Err(format!("import {source}: {e}")),
            };
        }
        Err(e) => return Err(format!("import {source}: {e}")),
    };
    // normalizing drops what says the specifier names a directory: a
    // trailing `/`, or a last segment of `.` / `..`
    if matches!(source.rsplit('/').next(), Some("" | "." | "..")) {
        joined.push("");
    }
    let Some(found) = resolver.load_path(utf8(&joined, source)?) else {
        return Ok(None);
    };
    compiled(source, PathBuf::from(found), text, require).map(Some)
}

pub(super) fn utf8<'p>(path: &'p Path, source: &str) -> Result<&'p str, String> {
    path.to_str()
        .ok_or_else(|| format!("import {source}: {} is not UTF-8", path.display()))
}

/// The virtual path a built-in module loads under; one tr does not
/// implement is an error naming it.
fn builtin(source: &str, name: &str) -> Result<PathBuf, String> {
    super::load_builtin::builtin_module_path(name)
        .ok_or_else(|| format!("import {source}: built-in module node:{name} is not supported yet"))
}

/// The canonical path of a found file tr compiles; a file of another
/// kind is an error naming it. A CommonJS file loads through `require`
/// only: an import of one is not supported yet.
fn compiled(source: &str, found: PathBuf, text: bool, require: bool) -> Result<PathBuf, String> {
    if let Some(ext) = uncompiled_extension(&found).filter(|_| !text)
        && !(require && matches!(ext, "cjs" | "cts"))
    {
        return Err(format!(
            "import {source}: {} is a .{ext} file; tr does not load .{ext} modules yet \
             (it compiles .ts, .mts, .tsx, .js, .mjs and .jsx)",
            found.display()
        ));
    }
    found
        .canonicalize()
        .map_err(|e| format!("canonicalize {}: {e}", found.display()))
}

/// `path` with `.` segments dropped and each `..` taking off the
/// segment before it, without asking the file system (Bun and Node
/// join specifiers this way: `./a/../b` needs no directory `a`).
pub(super) fn lexical(path: &Path) -> PathBuf {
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
/// module. Bun loads `.cts` / `.cjs` as CommonJS and `.txt` as data;
/// tr loads a CommonJS file through `require` only, and no `.txt`. A `.json` file is a JSON module
/// (`load_json`). A `.tsx` / `.jsx` file
/// compiles under the TSX dialect, which refuses a JSX element rather
/// than reading `<a>b</a>/g` as a cast compared with a regex. An
/// extensionless file is JavaScript to Bun as well.
fn uncompiled_extension(path: &Path) -> Option<&str> {
    let ext = path.extension()?.to_str()?;
    (!matches!(ext, "ts" | "mts" | "tsx" | "js" | "mjs" | "jsx" | "json")).then_some(ext)
}

#[cfg(test)]
#[path = "resolve_path_tests.rs"]
mod tests;
