//! `package.json` `"exports"` and `"imports"`: Node's
//! `PACKAGE_EXPORTS_RESOLVE`, `PACKAGE_IMPORTS_RESOLVE`,
//! `PACKAGE_IMPORTS_EXPORTS_RESOLVE`, `PACKAGE_TARGET_RESOLVE` and
//! `PATTERN_KEY_COMPARE`.
//!
//! Where the prose of Node's resolution algorithm and its implementation
//! (`lib/internal/modules/esm/resolve.js`) differ, this follows the
//! implementation, which is what programs run against:
//! - an array target skips a `null` entry and goes on to the next one;
//! - empty path segments in a target (`./a//b`) are accepted (Node only
//!   prints a deprecation warning).

use crate::ResolveError;
use crate::json::{Object, Value};
use crate::specifier::is_url;
use alloc::string::{String, ToString};
use core::cmp::Ordering;

/// Where an `exports` / `imports` entry points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    /// A path inside the package, `./`-prefixed and relative to the
    /// directory holding `package.json`, in URL path form (see
    /// [`url_path_to_file_path`](crate::url_path_to_file_path)).
    Path(String),
    /// A bare specifier an `imports` entry maps to; resolve it again as a
    /// package from the importing package's directory.
    Package(String),
    /// A `node:` builtin an `imports` entry maps to, prefix removed. Node
    /// rejects URL targets here (`ERR_INVALID_PACKAGE_TARGET`); Bun accepts
    /// `node:` ones, and every program Bun runs must keep running.
    Builtin(String),
}

/// `PACKAGE_TARGET_RESOLVE` has three outcomes: no condition matched
/// (`undefined`), explicitly excluded (`null`), or a target.
enum Outcome {
    Undefined,
    Null,
    Found(Resolved),
}

struct Ctx<'a> {
    key: &'a str,
    pattern_match: Option<&'a str>,
    is_imports: bool,
    conditions: &'a [&'a str],
}

/// Resolve `subpath` (`.` or `./x`) through a package's `"exports"` value
/// under `conditions` (`"default"` always matches). Conditions are tried
/// in the key order of the `package.json`, not the order of `conditions`.
///
/// ```
/// use torajs_resolve::{json, resolve_exports, Resolved};
/// let exports = json::parse(r#"{".": {"import": "./i.mjs", "default": "./d.js"},
///                                "./f/*": "./lib/*.js"}"#).unwrap();
/// let r = resolve_exports(&exports, ".", &["node", "import"]).unwrap();
/// assert_eq!(r, Resolved::Path("./i.mjs".into()));
/// let r = resolve_exports(&exports, "./f/a/b", &[]).unwrap();
/// assert_eq!(r, Resolved::Path("./lib/a/b.js".into()));
/// ```
pub fn resolve_exports(
    exports: &Value,
    subpath: &str,
    conditions: &[&str],
) -> Result<Resolved, ResolveError> {
    let not_exported = || ResolveError::PackagePathNotExported {
        subpath: String::from(subpath),
    };
    if is_main_sugar(exports)? {
        if subpath != "." {
            return Err(not_exported());
        }
        let ctx = Ctx {
            key: ".",
            pattern_match: None,
            is_imports: false,
            conditions,
        };
        return found_or(target_resolve(exports, &ctx)?, not_exported);
    }
    let Value::Object(map) = exports else {
        return Err(not_exported());
    };
    match_subpath_map(map, subpath, false, conditions, not_exported)
}

/// Resolve a `#` specifier through the `"imports"` value of the package
/// that encloses the importing module (`None` when there is no such
/// package or it has no `"imports"` object).
pub fn resolve_imports(
    imports: Option<&Value>,
    specifier: &str,
    conditions: &[&str],
) -> Result<Resolved, ResolveError> {
    if specifier == "#" || specifier.ends_with('/') {
        return Err(ResolveError::InvalidModuleSpecifier {
            specifier: String::from(specifier),
            reason: "not a valid internal imports specifier name",
        });
    }
    let not_defined = || ResolveError::PackageImportNotDefined {
        specifier: String::from(specifier),
    };
    match imports {
        Some(Value::Object(map)) => {
            match_subpath_map(map, specifier, true, conditions, not_defined)
        }
        _ => Err(not_defined()),
    }
}

/// Node `isConditionalExportsMainSugar`: a string, an array, or an object
/// whose keys do not start with `.` is the target of `"."` itself. Keys
/// of both kinds in one object are a configuration error.
fn is_main_sugar(exports: &Value) -> Result<bool, ResolveError> {
    match exports {
        Value::String(_) | Value::Array(_) => Ok(true),
        Value::Object(map) => {
            let mut sugar = None;
            for key in map.keys() {
                let this = key.is_empty() || !key.starts_with('.');
                match sugar {
                    None => sugar = Some(this),
                    Some(s) if s != this => {
                        return Err(ResolveError::InvalidPackageConfig {
                            reason: "\"exports\" cannot contain some keys starting with '.' and some not",
                        });
                    }
                    Some(_) => {}
                }
            }
            Ok(sugar.unwrap_or(false))
        }
        _ => Ok(false),
    }
}

/// `PACKAGE_IMPORTS_EXPORTS_RESOLVE`: an exact key without `*` wins;
/// otherwise the most specific single-`*` pattern key.
fn match_subpath_map(
    map: &Object,
    request: &str,
    is_imports: bool,
    conditions: &[&str],
    missing: impl Fn() -> ResolveError,
) -> Result<Resolved, ResolveError> {
    let exact_ok = !request.contains('*') && (is_imports || !request.ends_with('/'));
    if let Some(target) = map.get(request).filter(|_| exact_ok) {
        let ctx = Ctx {
            key: request,
            pattern_match: None,
            is_imports,
            conditions,
        };
        return found_or(target_resolve(target, &ctx)?, missing);
    }
    let mut best: Option<(&str, &str)> = None;
    for key in map.keys() {
        let Some(star) = key.find('*') else { continue };
        let trailer = &key[star + 1..];
        if request.starts_with(&key[..star])
            && request.len() >= key.len()
            && request.ends_with(trailer)
            && key.rfind('*') == Some(star)
            && pattern_key_compare(best.map_or("", |b| b.0), key) == Ordering::Greater
        {
            best = Some((key, &request[star..request.len() - trailer.len()]));
        }
    }
    let Some((key, pattern_match)) = best else {
        return Err(missing());
    };
    let target = map.get(key).unwrap_or(&Value::Null);
    let ctx = Ctx {
        key,
        pattern_match: Some(pattern_match),
        is_imports,
        conditions,
    };
    found_or(target_resolve(target, &ctx)?, missing)
}

fn found_or(
    outcome: Outcome,
    missing: impl Fn() -> ResolveError,
) -> Result<Resolved, ResolveError> {
    match outcome {
        Outcome::Found(r) => Ok(r),
        Outcome::Undefined | Outcome::Null => Err(missing()),
    }
}

/// `PATTERN_KEY_COMPARE`, as Node's `patternKeyCompare`: `Greater` means
/// `b` is more specific than `a` (a longer prefix before `*`, then a
/// longer key).
pub fn pattern_key_compare(a: &str, b: &str) -> Ordering {
    let a_star = a.find('*');
    let b_star = b.find('*');
    let base_a = a_star.map_or(a.len(), |i| i + 1);
    let base_b = b_star.map_or(b.len(), |i| i + 1);
    match base_b.cmp(&base_a) {
        Ordering::Equal => {}
        other => return other,
    }
    if a_star.is_none() {
        return Ordering::Greater;
    }
    if b_star.is_none() {
        return Ordering::Less;
    }
    b.len().cmp(&a.len())
}

fn target_resolve(target: &Value, ctx: &Ctx<'_>) -> Result<Outcome, ResolveError> {
    match target {
        Value::String(s) => target_string(s, ctx).map(Outcome::Found),
        Value::Array(items) => {
            let mut last: Result<Outcome, ResolveError> = Ok(Outcome::Undefined);
            for item in items {
                match target_resolve(item, ctx) {
                    Ok(Outcome::Found(r)) => return Ok(Outcome::Found(r)),
                    Ok(Outcome::Undefined) => {}
                    Ok(Outcome::Null) => last = Ok(Outcome::Null),
                    Err(e @ ResolveError::InvalidPackageTarget { .. }) => last = Err(e),
                    Err(e) => return Err(e),
                }
            }
            if items.is_empty() {
                Ok(Outcome::Null)
            } else {
                last
            }
        }
        Value::Object(map) => {
            if map.keys().any(is_array_index) {
                return Err(ResolveError::InvalidPackageConfig {
                    reason: "\"exports\" cannot contain numeric property keys",
                });
            }
            for (cond, value) in map.iter() {
                if cond == "default" || ctx.conditions.contains(&cond) {
                    match target_resolve(value, ctx)? {
                        Outcome::Undefined => {}
                        other => return Ok(other),
                    }
                }
            }
            Ok(Outcome::Undefined)
        }
        Value::Null => Ok(Outcome::Null),
        Value::Bool(b) => Err(invalid_target(ctx, if *b { "true" } else { "false" })),
        Value::Number(n) => Err(invalid_target(ctx, n)),
    }
}

fn invalid_target(ctx: &Ctx<'_>, target: &str) -> ResolveError {
    ResolveError::InvalidPackageTarget {
        key: String::from(ctx.key),
        target: String::from(target),
    }
}

fn substitute(target: &str, pattern_match: Option<&str>) -> String {
    match pattern_match {
        Some(m) => target.replace('*', m),
        None => target.to_string(),
    }
}

fn target_string(target: &str, ctx: &Ctx<'_>) -> Result<Resolved, ResolveError> {
    let Some(rest) = target.strip_prefix("./") else {
        if ctx.is_imports && !target.starts_with("../") && !target.starts_with('/') {
            if let Some(name) = target.strip_prefix("node:") {
                let name = substitute(name, ctx.pattern_match);
                crate::specifier::builtin(&name)?;
                return Ok(Resolved::Builtin(name));
            }
            if !is_url(target) {
                return Ok(Resolved::Package(substitute(target, ctx.pattern_match)));
            }
        }
        return Err(invalid_target(ctx, target));
    };
    if has_forbidden_segment(rest) {
        return Err(invalid_target(ctx, target));
    }
    if let Some(m) = ctx.pattern_match
        && has_forbidden_segment(m)
    {
        return Err(ResolveError::InvalidModuleSpecifier {
            specifier: ctx.key.replace('*', m),
            reason: "request is not a valid match in pattern",
        });
    }
    Ok(Resolved::Path(substitute(target, ctx.pattern_match)))
}

/// Whether a `/`- or `\`-separated path has a `.`, `..` or `node_modules`
/// segment, in any case and with any of their characters percent-encoded
/// (Node's `invalidSegmentRegEx` without the empty-segment branch, which
/// only warns).
fn has_forbidden_segment(path: &str) -> bool {
    path.split(['/', '\\']).any(|seg| {
        let mut buf = [0u8; 12];
        let Some(decoded) = decode_short(seg, &mut buf) else {
            return false;
        };
        decoded == b"." || decoded == b".." || decoded.eq_ignore_ascii_case(b"node_modules")
    })
}

/// Percent-decode `seg` into `buf`; `None` when it decodes to more than
/// `buf` holds (too long to be one of the forbidden names).
fn decode_short<'b>(seg: &str, buf: &'b mut [u8; 12]) -> Option<&'b [u8]> {
    let bytes = seg.as_bytes();
    let (mut i, mut n) = (0, 0);
    while i < bytes.len() {
        let b = match (bytes[i], bytes.get(i + 1..i + 3)) {
            (b'%', Some(&[h, l])) if h.is_ascii_hexdigit() && l.is_ascii_hexdigit() => {
                i += 3;
                hex(h) * 16 + hex(l)
            }
            (b, _) => {
                i += 1;
                b
            }
        };
        *buf.get_mut(n)? = b;
        n += 1;
    }
    Some(&buf[..n])
}

pub(crate) fn hex(d: u8) -> u8 {
    match d {
        b'0'..=b'9' => d - b'0',
        b'a'..=b'f' => d - b'a' + 10,
        _ => d - b'A' + 10,
    }
}

/// ECMA-262 §6.1.7 array index: the canonical decimal form of an integer
/// in `0..2^32 - 1`.
fn is_array_index(key: &str) -> bool {
    let canonical = key == "0" || (!key.starts_with('0') && !key.is_empty());
    canonical
        && key.len() <= 10
        && key.bytes().all(|b| b.is_ascii_digit())
        && key.parse::<u64>().is_ok_and(|n| n < 0xFFFF_FFFF)
}

#[cfg(test)]
#[path = "target_tests.rs"]
mod tests;
