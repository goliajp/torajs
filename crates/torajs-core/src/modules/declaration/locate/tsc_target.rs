//! The declaration file tsc reads for a subpath of a package's
//! `"exports"`, or a specifier of its `"imports"`.
//!
//! tsc under `moduleResolution: bundler` picks the key as Node does,
//! then walks the target with the conditions `import` and `types` (and
//! `default`) in the key order of the `package.json`, reading each
//! string target as a declaration: a `.d.ts` as named, a JavaScript
//! path's `.d.ts` beside it, TypeScript source before either. Unlike
//! Node, a target whose file is missing or that is invalid does not
//! end the walk: the next matching condition is tried. A `types@<range>` condition is
//! matched against tsc's own version, which this reader does not
//! know, so it reads as opaque. An `"imports"` target may also name a
//! package, which is read as that bare specifier.

use std::path::{Path, PathBuf};

use torajs_resolve::json::{Object, Value};
use torajs_resolve::{pattern_key_compare, url_path_to_file_path};

use super::Lookup;

const TSC_CONDITIONS: &[&str] = &["default", "import", "types"];

/// How walking one target ends.
enum Walk {
    /// tsc reads this (a missing file excepted)
    Read(Lookup),
    /// a `null` target ends the walk with nothing
    Stop,
    /// nothing here; the walk goes on
    Next,
    /// an `"imports"` target naming a package: this bare specifier
    Bare(String),
}

/// What tsc reads for `subpath` (`.`, `./x`) of the `"exports"` value
/// `exports` of the package in `dir`.
pub(super) fn declared_through(dir: &Path, exports: &Value, subpath: &str) -> Lookup {
    let walk = match exports {
        Value::Object(o) if dotted(o) => match keyed(o, subpath) {
            Some((target, rest, pattern)) => walk(dir, target, &rest, pattern, false),
            None => Walk::Stop,
        },
        _ if subpath == "." => walk(dir, exports, "", false, false),
        _ => Walk::Stop,
    };
    match walk {
        Walk::Read(l) => l,
        Walk::Stop | Walk::Next | Walk::Bare(_) => Lookup::Missing,
    }
}

/// What tsc reads for the specifier `specifier` (`#x`) of the
/// `"imports"` value `imports` of the package in `dir`, or `Err` with
/// the bare specifier its target names a package by.
pub(super) fn declared_imported(
    dir: &Path,
    imports: &Value,
    specifier: &str,
) -> Result<Lookup, String> {
    let Value::Object(o) = imports else {
        return Ok(Lookup::Missing);
    };
    let walk = match keyed(o, specifier) {
        Some((target, rest, pattern)) => walk(dir, target, &rest, pattern, true),
        None => Walk::Stop,
    };
    match walk {
        Walk::Read(l) => Ok(l),
        Walk::Bare(s) => Err(s),
        Walk::Stop | Walk::Next => Ok(Lookup::Missing),
    }
}

/// Whether the `"exports"` object `o` maps subpaths, not conditions.
fn dotted(o: &Object) -> bool {
    (o.keys()).any(|k| k.as_str().is_some_and(|k| k.starts_with('.')))
}

/// The entry of `exports` `subpath` selects: its target, the text that
/// fills it, and whether the key is a `*` pattern.
fn keyed<'a>(exports: &'a Object, subpath: &str) -> Option<(&'a Value, String, bool)> {
    if !subpath.ends_with('/')
        && !subpath.contains('*')
        && let Some(t) = exports.get(subpath)
    {
        return Some((t, String::new(), false));
    }
    let mut keys: Vec<&str> = (exports.keys())
        .filter_map(|k| k.as_str())
        .filter(|k| k.matches('*').count() == 1 || k.ends_with('/'))
        .collect();
    keys.sort_by(|a, b| pattern_key_compare(a, b));
    keys.into_iter().find_map(|k| {
        let t = exports.get(k)?;
        match k.split_once('*') {
            Some((pre, post)) => {
                let m = subpath.strip_prefix(pre)?.strip_suffix(post)?;
                Some((t, m.to_string(), true))
            }
            None => Some((t, subpath.strip_prefix(k)?.to_string(), false)),
        }
    })
}

fn walk(dir: &Path, target: &Value, fill: &str, pattern: bool, imports: bool) -> Walk {
    match target {
        Value::String(s) => match s.as_str() {
            Some(t) => read_target(dir, t, fill, pattern, imports),
            None => Walk::Stop,
        },
        Value::Object(o) => {
            for (k, v) in o.iter() {
                let Some(k) = k.as_str() else {
                    continue;
                };
                if k.starts_with("types@") {
                    return Walk::Read(Lookup::Opaque);
                }
                if TSC_CONDITIONS.contains(&k) {
                    match walk(dir, v, fill, pattern, imports) {
                        Walk::Next => {}
                        w => return w,
                    }
                }
            }
            Walk::Next
        }
        Value::Array(vs) => {
            for v in vs {
                match walk(dir, v, fill, pattern, imports) {
                    Walk::Next => {}
                    w => return w,
                }
            }
            Walk::Next
        }
        Value::Null => Walk::Stop,
        _ => Walk::Next,
    }
}

/// A string target, as tsc reads it.
fn read_target(dir: &Path, target: &str, fill: &str, pattern: bool, imports: bool) -> Walk {
    let bad = |p: &str| (p.split('/')).any(|s| matches!(s, "." | ".." | "node_modules"));
    // tsc passes over an invalid target to the next one, as it does a
    // missing file
    let Some(inner) = target.strip_prefix("./") else {
        if !imports || target.starts_with(['.', '/']) || target.contains(':') {
            return Walk::Next;
        }
        return Walk::Bare(if pattern {
            target.replace('*', fill)
        } else {
            format!("{target}{fill}")
        });
    };
    if (!pattern && !fill.is_empty() && !target.ends_with('/')) || bad(inner) || bad(fill) {
        return Walk::Next;
    }
    let path = if pattern {
        inner.replace('*', fill)
    } else {
        format!("{inner}{fill}")
    };
    // tsc takes the target as a path, not a URL
    let Ok(path) = url_path_to_file_path(&path) else {
        return Walk::Read(Lookup::Opaque);
    };
    match declaration_at(&dir.join(path)) {
        Lookup::Missing => Walk::Next,
        l => Walk::Read(l),
    }
}

/// What tsc reads for the package path `path`, as it reads a
/// `"types"` or `"exports"` target: a declaration file as named,
/// TypeScript source (opaque here), or the same for the path with its
/// JavaScript extension swapped, TypeScript source first.
pub(super) fn declaration_at(path: &Path) -> Lookup {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return Lookup::Missing;
    };
    let named = |exts: &[&str]| exts.iter().any(|e| name.ends_with(e));
    if named(&[".d.ts", ".d.mts", ".d.cts"]) {
        return is(path.to_path_buf(), Lookup::Found).unwrap_or(Lookup::Missing);
    }
    if named(&[".ts", ".tsx", ".mts", ".cts"]) {
        return is(path.to_path_buf(), opaque).unwrap_or(Lookup::Missing);
    }
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return Lookup::Missing;
    };
    tried(path, stem, swapped(ext).unwrap_or(&[]))
}

/// What tsc reads for the package path `path` a specifier names: as
/// [`declaration_at`], and for a name without a JavaScript or
/// TypeScript extension, the name with one added.
pub(super) fn declaration_named(path: &Path) -> Lookup {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return Lookup::Missing;
    };
    let typed = [".ts", ".tsx", ".mts", ".cts"]
        .iter()
        .any(|e| name.ends_with(e));
    match name.rsplit_once('.') {
        _ if typed => declaration_at(path),
        Some((_, ext)) if swapped(ext).is_some() => declaration_at(path),
        _ => tried(path, name, &[("ts", false), ("tsx", false), ("d.ts", true)]),
    }
}

/// The extensions tsc tries in place of the JavaScript extension `ext`,
/// each with whether it names a declaration file.
fn swapped(ext: &str) -> Option<&'static [(&'static str, bool)]> {
    Some(match ext {
        "mjs" => &[("mts", false), ("d.mts", true)],
        "cjs" => &[("cts", false), ("d.cts", true)],
        "jsx" => &[("tsx", false), ("ts", false), ("d.ts", true)],
        "js" => &[("ts", false), ("tsx", false), ("d.ts", true)],
        _ => return None,
    })
}

/// The first of `stem` with each extension of `tries` beside `path`
/// that is a file.
fn tried(path: &Path, stem: &str, tries: &[(&str, bool)]) -> Lookup {
    (tries.iter())
        .find_map(|&(e, decl)| {
            let p = path.with_file_name(format!("{stem}.{e}"));
            is(p, if decl { Lookup::Found } else { opaque })
        })
        .unwrap_or(Lookup::Missing)
}

fn is(p: PathBuf, l: fn(PathBuf) -> Lookup) -> Option<Lookup> {
    p.is_file().then(|| l(p))
}

fn opaque(_: PathBuf) -> Lookup {
    Lookup::Opaque
}
