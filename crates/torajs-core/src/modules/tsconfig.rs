//! `compilerOptions.paths` from the `tsconfig.json` nearest each
//! importing file, read the way Bun reads it: from the importer's
//! directory upward, the first directory holding a `tsconfig.json` (or
//! else a `jsconfig.json`) decides, and when that file declares neither
//! `paths` nor `baseUrl`, directly or through `extends`, nothing is
//! mapped even if a parent directory's file declares some.
//!
//! `paths` targets are relative to `baseUrl` when one is set, else to
//! the directory of the file declaring `paths`. A bare specifier that
//! `paths` does not resolve is looked up under `baseUrl` before
//! `node_modules`.
//!
//! The JSX options are read from the working directory's config
//! instead ([`jsx_options`]).

use super::resolve_path::{lexical, utf8};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use torajs_resolve::{FileSystem, Resolver, Tsconfig, TsconfigPaths};

/// What the nearest config and the files it extends declare.
#[derive(Default)]
struct Declared {
    /// `paths` and the directory of the file declaring them
    paths: Option<(PathBuf, TsconfigPaths)>,
    /// the directory `baseUrl` names
    base_url: Option<PathBuf>,
}

thread_local! {
    /// Per directory, what applies to a file in it. Filled on demand
    /// and cleared when a build starts resolving, so an edited config
    /// is read again by the next build in the same process.
    static NEAREST: RefCell<HashMap<PathBuf, Option<Rc<Declared>>>> =
        RefCell::new(HashMap::new());
    /// The configs already reported as not JSON with comments, kept
    /// across [`reset`] so one that is read again is not reported twice.
    static WARNED: RefCell<HashSet<PathBuf>> = RefCell::new(HashSet::new());
}

/// Forget every config read so far.
pub(super) fn reset() {
    NEAREST.with(|m| m.borrow_mut().clear());
}

/// The first of `targets`, joined to `dir`, that names a file.
fn first_found<F: FileSystem>(
    dir: &Path,
    targets: &[String],
    source: &str,
    resolver: &Resolver<'_, F>,
) -> Result<Option<String>, String> {
    for target in targets {
        let joined = lexical(&dir.join(target));
        if let Some(found) = resolver.load_path(utf8(&joined, source)?) {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

/// The file `source`, imported from a file in `base_dir`, names
/// through the nearest config: the targets of the best matching
/// `paths` key in order, each probed for extensions and `index` files,
/// the first found winning; then, for a package-style (`bare`)
/// specifier, the file it names under `baseUrl`. `None` when neither
/// finds a file, so resolution goes on to `node_modules`.
pub(super) fn mapped<F: FileSystem>(
    base_dir: &Path,
    source: &str,
    bare: bool,
    resolver: &Resolver<'_, F>,
) -> Result<Option<String>, String> {
    let Some(declared) = nearest(base_dir) else {
        return Ok(None);
    };
    if let Some((dir, paths)) = &declared.paths {
        let targets: Vec<String> = paths.candidates(source).collect();
        let root = declared.base_url.as_ref().unwrap_or(dir);
        if let Some(found) = first_found(root, &targets, source, resolver)? {
            return Ok(Some(found));
        }
    }
    if bare && let Some(base) = &declared.base_url {
        let joined = lexical(&base.join(source));
        return Ok(resolver.load_path(utf8(&joined, source)?));
    }
    Ok(None)
}

fn nearest(dir: &Path) -> Option<Rc<Declared>> {
    if let Some(hit) = NEAREST.with(|m| m.borrow().get(dir).cloned()) {
        return hit;
    }
    let found = match config_in(dir) {
        Some(config) => declared(&config).map(Rc::new),
        None => dir.parent().and_then(nearest),
    };
    NEAREST.with(|m| m.borrow_mut().insert(dir.to_path_buf(), found.clone()));
    found
}

/// The config file `dir` itself holds: `tsconfig.json`, else
/// `jsconfig.json`.
fn config_in(dir: &Path) -> Option<PathBuf> {
    ["tsconfig.json", "jsconfig.json"]
        .iter()
        .map(|name| dir.join(name))
        .find(|p| p.is_file())
}

/// What `config` declares, a field it leaves out taken from the file
/// it `extends`.
fn declared(config: &Path) -> Option<Declared> {
    let mut out = Declared::default();
    walk_extends(config, |dir, parsed| {
        if out.paths.is_none()
            && let Some(paths) = parsed.paths()
        {
            out.paths = Some((dir.to_path_buf(), paths.clone()));
        }
        if out.base_url.is_none()
            && let Some(base) = parsed.base_url()
        {
            let named = lexical(&dir.join(base));
            out.base_url = Some(named.canonicalize().unwrap_or(named));
        }
        out.paths.is_some() && out.base_url.is_some()
    });
    (out.paths.is_some() || out.base_url.is_some()).then_some(out)
}

/// Hands `each` the directory and contents of `config`, then of the
/// file it `extends`, and so on, until `each` returns true or the
/// chain ends. Bun follows only an `extends` that is a path to the
/// file itself (`./base.json`, not `./base`, a package name or an
/// array). A config that is not JSON with comments is reported once
/// and ends the chain, as Bun reads it as declaring nothing.
fn walk_extends(config: &Path, mut each: impl FnMut(&Path, &Tsconfig) -> bool) {
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut next = Some(config.to_path_buf());
    while let Some(config) = next.take() {
        // canonical, so a link back into the chain still ends it
        let Ok(config) = config.canonicalize() else {
            break;
        };
        if seen.contains(&config) {
            break;
        }
        seen.push(config.clone());
        let Ok(text) = std::fs::read_to_string(&config) else {
            break;
        };
        let parsed = match Tsconfig::parse(&text) {
            Ok(parsed) => parsed,
            Err(e) => {
                if WARNED.with(|w| w.borrow_mut().insert(config.clone())) {
                    eprintln!("warning: ignoring {}: {e}", config.display());
                }
                break;
            }
        };
        let Some(dir) = config.parent() else {
            break;
        };
        if each(dir, &parsed) {
            break;
        }
        next = parsed
            .extends()
            .filter(|b| b.starts_with("./") || b.starts_with("../") || b.starts_with('/'))
            .map(|b| lexical(&dir.join(b)))
            .filter(|b| b.is_file());
    }
}

/// The `compilerOptions.jsx*` options of one config, as written.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct JsxOptions {
    /// the config file the options were read from
    pub file: PathBuf,
    pub jsx: Option<String>,
    pub factory: Option<String>,
    pub fragment: Option<String>,
    pub import_source: Option<String>,
}

/// The JSX options of the config in `dir` itself (`tsconfig.json`,
/// else `jsconfig.json`), each taken from the first file along its
/// `extends` chain that sets it. Bun 1.4.4 reads these from the
/// working directory only: not from a parent of it, and not from the
/// config nearest each file. `None` when `dir` holds no config.
///
/// An empty `dir` names the working directory without asking for its
/// path: on macOS `getcwd` alone costs about ten times the two failed
/// `stat`s that find no config there, and no config is the common case.
pub fn jsx_options(dir: &Path) -> Option<JsxOptions> {
    let file = config_in(dir)?;
    let mut out = JsxOptions {
        file: file.canonicalize().unwrap_or_else(|_| file.clone()),
        ..JsxOptions::default()
    };
    walk_extends(&file, |_, parsed| {
        let fields = [
            (&mut out.jsx, parsed.jsx()),
            (&mut out.factory, parsed.jsx_factory()),
            (&mut out.fragment, parsed.jsx_fragment_factory()),
            (&mut out.import_source, parsed.jsx_import_source()),
        ];
        let mut all = true;
        for (slot, value) in fields {
            if slot.is_none() {
                *slot = value.map(String::from);
            }
            all &= slot.is_some();
        }
        all
    });
    Some(out)
}

#[cfg(test)]
#[path = "tsconfig_tests.rs"]
mod tests;
