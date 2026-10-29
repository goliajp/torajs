//! Package and `#` specifiers against a caller-supplied file system:
//! Node's `PACKAGE_RESOLVE`, `PACKAGE_SELF_RESOLVE` and
//! `LOOKUP_PACKAGE_SCOPE`, with Bun's `"main"` and `node_modules`
//! behaviour where Bun and Node differ (Bun runs more programs):
//! - a `node_modules/<name>` directory without `"exports"` that holds
//!   no file for the request does not end the search; the next
//!   `node_modules` up is tried;
//! - a `package.json` that is not JSON reads as absent;
//! - `"main"` and a directory's `index` are probed with extensions.

use crate::json::Value;
use crate::path::{
    MAIN_FIELD_EXTENSIONS, NODE_MODULES_EXTENSIONS, probe_file, probe_index, probe_rewritten,
};
use crate::{
    EXTENSIONS, PackageJson, ResolveError, Resolved, Specifier, resolve_exports, resolve_imports,
    url_path_to_file_path,
};
use alloc::string::String;

/// The file system resolution reads, supplied by the caller. Paths are
/// `/`-separated; the ones the resolver builds start with the directory
/// it was given.
pub trait FileSystem {
    /// Whether `path` is a regular file, following symbolic links.
    fn is_file(&self, path: &str) -> bool;
    /// Whether `path` is a directory, following symbolic links.
    fn is_dir(&self, path: &str) -> bool;
    /// The text of the file at `path`, `None` when it cannot be read.
    fn read_file(&self, path: &str) -> Option<String>;
}

/// What a specifier resolved to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Module {
    /// A file path built from the starting directory.
    File(String),
    /// A Node builtin, `node:` prefix removed.
    Builtin(String),
}

/// Resolution over one file system with one condition set.
#[derive(Debug, Clone, Copy)]
pub struct Resolver<'a, F: ?Sized> {
    fs: &'a F,
    conditions: &'a [&'a str],
}

impl<'a, F: FileSystem + ?Sized> Resolver<'a, F> {
    /// A resolver matching `exports` / `imports` conditions against
    /// `conditions` (`"default"` always matches).
    pub fn new(fs: &'a F, conditions: &'a [&'a str]) -> Self {
        Resolver { fs, conditions }
    }

    /// The file a relative or absolute specifier names, already joined
    /// into `path`: [`resolve_file`](crate::resolve_file)'s file probes,
    /// then, for a directory, its `package.json` `"main"` (probed with
    /// [`MAIN_FIELD_EXTENSIONS`](crate::MAIN_FIELD_EXTENSIONS)) and its
    /// `index`. Inside `node_modules` the probes use
    /// [`NODE_MODULES_EXTENSIONS`](crate::NODE_MODULES_EXTENSIONS).
    pub fn load_path(&self, path: &str) -> Option<String> {
        let order = extension_order(path);
        probe_file(path, order, &mut |p| self.fs.is_file(p))
            .or_else(|| self.load_directory(path.trim_end_matches('/'), order))
    }

    /// Resolve a package specifier (`pkg`, `@s/pkg/sub`) imported from a
    /// module in `from_dir`: the enclosing package's own name through its
    /// `"exports"` (`PACKAGE_SELF_RESOLVE`), else each `node_modules`
    /// from `from_dir` up to the root. A builtin name resolves to
    /// [`Module::Builtin`].
    ///
    /// # Errors
    ///
    /// [`ResolveError::ModuleNotFound`] when no package has the file,
    /// the errors of [`resolve_exports`] for a package with `"exports"`,
    /// and those of [`Specifier::parse`].
    pub fn resolve_package(&self, specifier: &str, from_dir: &str) -> Result<Module, ResolveError> {
        let (name, key) = match Specifier::parse(specifier)? {
            Specifier::Bare { name, subpath } => (name, subpath.to_key()),
            Specifier::Builtin(b) => return Ok(Module::Builtin(String::from(b))),
            _ => {
                return Err(ResolveError::InvalidModuleSpecifier {
                    specifier: String::from(specifier),
                    reason: "not a package specifier",
                });
            }
        };
        let not_found = || not_found(specifier, from_dir);
        if let Some((scope, pkg)) = self.package_scope(from_dir)
            && pkg.name() == Some(name)
            && let Some(exports) = pkg.exports()
        {
            return self.exports_target(&scope, exports, &key, &not_found);
        }
        let mut dir = Some(from_dir.trim_end_matches('/'));
        while let Some(d) = dir {
            dir = parent(d);
            if last_segment(d) == "node_modules" {
                continue;
            }
            let pkg_dir = join(&join(d, "node_modules"), name);
            if !self.fs.is_dir(&pkg_dir) {
                continue;
            }
            if let Some(exports) = self
                .package_json(&pkg_dir)
                .as_ref()
                .and_then(|p| p.exports())
            {
                return self.exports_target(&pkg_dir, exports, &key, &not_found);
            }
            let hit = if key == "." {
                self.load_directory(&pkg_dir, NODE_MODULES_EXTENSIONS)
            } else {
                self.load_path(&join(&pkg_dir, &key))
            };
            if let Some(file) = hit {
                return Ok(Module::File(file));
            }
        }
        Err(not_found())
    }

    /// Resolve a `#` specifier imported from a module in `from_dir`
    /// through the `"imports"` of the nearest `package.json` above it
    /// (`LOOKUP_PACKAGE_SCOPE`, which stops at a `node_modules`
    /// directory). A bare target resolves as a package from the
    /// directory of that `package.json`.
    ///
    /// # Errors
    ///
    /// The errors of [`resolve_imports`], [`ResolveError::ModuleNotFound`]
    /// for a target file that does not exist, and those of
    /// [`Resolver::resolve_package`] for a bare target.
    pub fn resolve_hash(&self, specifier: &str, from_dir: &str) -> Result<Module, ResolveError> {
        let scope = self.package_scope(from_dir);
        let imports = scope.as_ref().and_then(|(_, p)| p.imports());
        let resolved = resolve_imports(imports, specifier, self.conditions)?;
        let dir = scope.as_ref().map_or("", |(d, _)| d.as_str());
        self.follow(dir, resolved, &|| not_found(specifier, from_dir))
    }

    fn exports_target(
        &self,
        pkg_dir: &str,
        exports: &Value,
        key: &str,
        not_found: &dyn Fn() -> ResolveError,
    ) -> Result<Module, ResolveError> {
        let resolved = resolve_exports(exports, key, self.conditions)?;
        self.follow(pkg_dir, resolved, not_found)
    }

    /// An `exports` / `imports` target: the file itself, else the same
    /// path with a JavaScript extension swapped for TypeScript; no other
    /// probing (Bun 1.4.4).
    fn follow(
        &self,
        pkg_dir: &str,
        resolved: Resolved,
        not_found: &dyn Fn() -> ResolveError,
    ) -> Result<Module, ResolveError> {
        match resolved {
            Resolved::Path(p) => {
                let path = join(pkg_dir, &url_path_to_file_path(&p)?);
                let mut is_file = |p: &str| self.fs.is_file(p);
                if is_file(&path) {
                    return Ok(Module::File(path));
                }
                probe_rewritten(&path, &mut is_file)
                    .map(Module::File)
                    .ok_or_else(not_found)
            }
            Resolved::Package(spec) => self.resolve_package(&spec, pkg_dir),
            Resolved::Builtin(name) => Ok(Module::Builtin(name)),
        }
    }

    /// A directory: `"main"` (file, then its `index`), then `index`.
    fn load_directory(&self, dir: &str, order: &[&str]) -> Option<String> {
        let mut is_file = |p: &str| self.fs.is_file(p);
        if let Some(main) = self.package_json(dir).as_ref().and_then(|p| p.main()) {
            let main = join(dir, main);
            let hit = probe_file(&main, MAIN_FIELD_EXTENSIONS, &mut is_file)
                .or_else(|| probe_index(&main, MAIN_FIELD_EXTENSIONS, &mut is_file));
            if hit.is_some() {
                return hit;
            }
        }
        probe_index(dir, order, &mut is_file)
    }

    fn package_json(&self, dir: &str) -> Option<PackageJson> {
        let text = self.fs.read_file(&join(dir, "package.json"))?;
        PackageJson::parse(&text).ok()
    }

    /// `LOOKUP_PACKAGE_SCOPE`: the nearest directory at or above `dir`
    /// with a `package.json`, not crossing a `node_modules` directory.
    fn package_scope(&self, dir: &str) -> Option<(String, PackageJson)> {
        let mut dir = Some(dir.trim_end_matches('/'));
        while let Some(d) = dir {
            if last_segment(d) == "node_modules" {
                return None;
            }
            if let Some(text) = self.fs.read_file(&join(d, "package.json")) {
                let pkg = PackageJson::parse(&text).unwrap_or_default();
                return Some((String::from(d), pkg));
            }
            dir = parent(d);
        }
        None
    }
}

fn not_found(specifier: &str, from_dir: &str) -> ResolveError {
    ResolveError::ModuleNotFound {
        specifier: String::from(specifier),
        from: String::from(from_dir),
    }
}

fn extension_order(path: &str) -> &'static [&'static str] {
    let dir = path.trim_end_matches('/');
    let dir = parent(dir).unwrap_or("");
    if dir.split('/').any(|s| s == "node_modules") {
        NODE_MODULES_EXTENSIONS
    } else {
        EXTENSIONS
    }
}

fn last_segment(dir: &str) -> &str {
    dir.rsplit('/').next().unwrap_or(dir)
}

/// The directory above `dir` (`""` is the root of an absolute path);
/// `None` above the root or the first segment of a relative path.
fn parent(dir: &str) -> Option<&str> {
    dir.rfind('/').map(|i| &dir[..i])
}

/// `rel` joined onto `dir` lexically: `.` segments dropped, `..` taking
/// off the segment before it, a trailing `/` kept. An absolute `rel`
/// replaces `dir`.
pub(crate) fn join(dir: &str, rel: &str) -> String {
    let mut out = String::from(if rel.starts_with('/') {
        ""
    } else {
        dir.trim_end_matches('/')
    });
    for seg in rel.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if let Some(i) = out.rfind('/') {
                    out.truncate(i);
                }
            }
            s => {
                out.push('/');
                out.push_str(s);
            }
        }
    }
    if rel.ends_with('/') || rel.ends_with("/.") || rel == "." {
        out.push('/');
    }
    out
}

#[cfg(test)]
#[path = "package_tests.rs"]
mod tests;
