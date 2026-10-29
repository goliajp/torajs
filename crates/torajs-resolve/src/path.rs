//! From a resolved target (a URL path) to a file path, and Bun's
//! extension probing order for relative and absolute specifiers.

use crate::ResolveError;
use crate::segment::hex;
use alloc::string::String;
use alloc::vec::Vec;

/// Turn a [`Resolved::Path`](crate::Resolved::Path) into a file path the
/// way Node's `new URL(target, packageURL)` followed by `fileURLToPath`
/// does on POSIX: tabs and newlines are dropped, `\` becomes `/`, a query
/// or fragment is cut off, and percent-escapes are decoded. An encoded
/// `/` and a `%` not followed by two hex digits are errors.
///
/// ```
/// use torajs_resolve::url_path_to_file_path;
/// assert_eq!(url_path_to_file_path("./dist/a%20b.js?v=1").unwrap(), "./dist/a b.js");
/// assert!(url_path_to_file_path("./a%2fb.js").is_err());
/// ```
///
/// # Errors
///
/// [`ResolveError::InvalidFileUrlPath`] for an encoded `/`, a malformed
/// percent-escape, or escapes that do not decode to UTF-8.
pub fn url_path_to_file_path(path: &str) -> Result<String, ResolveError> {
    let err = |reason| ResolveError::InvalidFileUrlPath {
        path: String::from(path),
        reason,
    };
    let mut raw = Vec::with_capacity(path.len());
    for b in path.bytes() {
        match b {
            b'\t' | b'\n' | b'\r' => {}
            b'?' | b'#' => break,
            b'\\' => raw.push(b'/'),
            _ => raw.push(b),
        }
    }
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        match (raw[i], raw.get(i + 1..i + 3)) {
            (b'%', Some(&[h, l])) if h.is_ascii_hexdigit() && l.is_ascii_hexdigit() => {
                let b = hex(h) * 16 + hex(l);
                if b == b'/' {
                    return Err(err("must not include encoded / characters"));
                }
                out.push(b);
                i += 3;
            }
            (b'%', _) => return Err(err("malformed percent-escape")),
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).map_err(|_| err("percent-escapes do not decode to UTF-8"))
}

/// The suffixes Bun appends to a path that does not name a file, in the
/// order it tries them outside `node_modules`. Checked against Bun 1.4.4.
pub const EXTENSIONS: &[&str] = &[
    ".tsx", ".jsx", ".mts", ".ts", ".mjs", ".js", ".cts", ".cjs", ".json",
];

/// The same suffixes in the order Bun tries them for a path inside a
/// `node_modules` directory. Checked against Bun 1.4.4.
pub const NODE_MODULES_EXTENSIONS: &[&str] = &[
    ".mjs", ".jsx", ".mts", ".js", ".cjs", ".tsx", ".ts", ".cts", ".json",
];

/// The suffixes Bun appends to a `package.json` `"main"` that names no
/// file, for the file and for its `index`; `.mjs` and `.mts` are not
/// tried. Checked against Bun 1.4.4.
pub const MAIN_FIELD_EXTENSIONS: &[&str] = &[".js", ".cjs", ".cts", ".tsx", ".ts", ".jsx", ".json"];

/// The TypeScript sources Bun tries in place of a JavaScript extension
/// (`./x.js` written for the emitted file, `./x.ts` on disk).
pub fn rewritten_extensions(ext: &str) -> &'static [&'static str] {
    match ext {
        ".js" | ".jsx" => &[".ts", ".tsx", ".mts"],
        ".mjs" => &[".mts"],
        ".cjs" => &[".cts"],
        _ => &[],
    }
}

/// Find the file a relative or absolute specifier names, already joined
/// into `path`, in Bun's order:
/// 1. `path` itself;
/// 2. `path` plus each of [`EXTENSIONS`];
/// 3. `path` with its JavaScript extension swapped for each of
///    [`rewritten_extensions`];
/// 4. `path/index` plus each of [`EXTENSIONS`].
///
/// A `path` ending in `/` names a directory and goes straight to step 4.
/// `is_file` is the caller's file system; it must answer `false` for
/// directories. A directory's own `package.json` and the `node_modules`
/// order are not looked at here; [`Resolver::load_path`] does both.
///
/// [`Resolver::load_path`]: crate::Resolver::load_path
///
/// ```
/// use torajs_resolve::resolve_file;
/// let disk = ["src/a.ts", "src/d/index.tsx"];
/// let is_file = |p: &str| disk.contains(&p);
/// assert_eq!(resolve_file("src/a.js", is_file).as_deref(), Some("src/a.ts"));
/// assert_eq!(resolve_file("src/d", is_file).as_deref(), Some("src/d/index.tsx"));
/// ```
pub fn resolve_file(path: &str, mut is_file: impl FnMut(&str) -> bool) -> Option<String> {
    probe_file(path, EXTENSIONS, &mut is_file)
        .or_else(|| probe_index(path, EXTENSIONS, &mut is_file))
}

fn probe(base: &str, ext: &str, is_file: &mut impl FnMut(&str) -> bool) -> Option<String> {
    let mut c = String::with_capacity(base.len() + ext.len());
    c.push_str(base);
    c.push_str(ext);
    is_file(&c).then_some(c)
}

/// Steps 1–3 of [`resolve_file`] with `extensions` for step 2; nothing
/// for a `path` ending in `/`.
pub(crate) fn probe_file(
    path: &str,
    extensions: &[&str],
    is_file: &mut impl FnMut(&str) -> bool,
) -> Option<String> {
    if path.ends_with('/') {
        return None;
    }
    probe(path, "", is_file)
        .or_else(|| extensions.iter().find_map(|e| probe(path, e, is_file)))
        .or_else(|| probe_rewritten(path, is_file))
}

/// Step 3 of [`resolve_file`] alone.
pub(crate) fn probe_rewritten(
    path: &str,
    is_file: &mut impl FnMut(&str) -> bool,
) -> Option<String> {
    let (stem, ext) = split_extension(path)?;
    rewritten_extensions(ext)
        .iter()
        .find_map(|e| probe(stem, e, is_file))
}

/// Step 4 of [`resolve_file`] with `extensions`.
pub(crate) fn probe_index(
    path: &str,
    extensions: &[&str],
    is_file: &mut impl FnMut(&str) -> bool,
) -> Option<String> {
    let mut index = String::from(path.trim_end_matches('/'));
    index.push_str("/index");
    extensions.iter().find_map(|e| probe(&index, e, is_file))
}

/// Split the extension (`.js`) off the last path segment, if it has one
/// after a non-empty stem.
fn split_extension(path: &str) -> Option<(&str, &str)> {
    let seg_start = path.rfind('/').map_or(0, |i| i + 1);
    let dot = path[seg_start..].rfind('.')?;
    (dot > 0).then(|| path.split_at(seg_start + dot))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probe(disk: &[&str], path: &str) -> Option<String> {
        resolve_file(path, |p| disk.contains(&p))
    }

    // each case was run against bun 1.4.4: files created, `import "<path>"`
    // run, and the winner removed until the import failed
    #[test]
    fn extension_order() {
        let all = [
            "h.tsx", "h.jsx", "h.mts", "h.ts", "h.mjs", "h.js", "h.cts", "h.cjs", "h.json",
        ];
        for i in 0..all.len() {
            assert_eq!(probe(&all[i..], "h").as_deref(), Some(all[i]));
        }
    }

    #[test]
    fn javascript_extension_rewrite() {
        assert_eq!(
            probe(&["x.tsx", "x.ts", "x.mts"], "x.js").as_deref(),
            Some("x.ts")
        );
        assert_eq!(probe(&["x.tsx", "x.mts"], "x.js").as_deref(), Some("x.tsx"));
        assert_eq!(probe(&["x.mts"], "x.jsx").as_deref(), Some("x.mts"));
        assert_eq!(probe(&["x.mts", "x.ts"], "x.mjs").as_deref(), Some("x.mts"));
        assert_eq!(probe(&["x.ts"], "x.mjs"), None);
        assert_eq!(probe(&["x.cts"], "x.cjs").as_deref(), Some("x.cts"));
        assert_eq!(probe(&["x.ts"], "x.cjs"), None);
        assert_eq!(probe(&["x.ts"], "x.json"), None);
        assert_eq!(probe(&["s.ts"], "s.ts.js"), None);
        // the literal file wins over a rewrite
        assert_eq!(probe(&["e.js", "e.ts"], "e.js").as_deref(), Some("e.js"));
        // appending wins over rewriting: ./q.js finds q.js.ts before q.ts
        assert_eq!(
            probe(&["q.js.ts", "q.ts"], "q.js").as_deref(),
            Some("q.js.ts")
        );
    }

    #[test]
    fn directories() {
        assert_eq!(
            probe(&["d/index.ts", "d/index.js"], "d").as_deref(),
            Some("d/index.ts")
        );
        assert_eq!(probe(&["d.ts", "d/index.ts"], "d").as_deref(), Some("d.ts"));
        // ./v.js where v.js is a directory: the rewrite to v.ts comes first
        assert_eq!(
            probe(&["v.js/index.ts", "v.ts"], "v.js").as_deref(),
            Some("v.ts")
        );
        assert_eq!(
            probe(&["w.js/index.ts"], "w.js").as_deref(),
            Some("w.js/index.ts")
        );
        assert_eq!(
            probe(&["r/index.tsx", "r/index.ts"], "r/").as_deref(),
            Some("r/index.tsx")
        );
        assert_eq!(
            probe(&["dd/index.json", "dd/index.cjs"], "dd").as_deref(),
            Some("dd/index.cjs")
        );
        assert_eq!(probe(&["m"], "m").as_deref(), Some("m"));
    }

    #[test]
    fn file_paths() {
        assert_eq!(url_path_to_file_path("./a\\b.js").unwrap(), "./a/b.js");
        assert_eq!(url_path_to_file_path("./a.js#x").unwrap(), "./a.js");
        assert_eq!(url_path_to_file_path("./a\t.js").unwrap(), "./a.js");
        assert_eq!(url_path_to_file_path("./%E2%9C%93").unwrap(), "./✓");
        assert_eq!(
            url_path_to_file_path("./%E2%9C%93%zz").unwrap_err().code(),
            "ERR_INVALID_FILE_URL_PATH"
        );
        assert_eq!(
            url_path_to_file_path("./a%").unwrap_err().code(),
            "ERR_INVALID_FILE_URL_PATH"
        );
        assert_eq!(url_path_to_file_path("./%5C").unwrap(), "./\\");
        assert_eq!(
            url_path_to_file_path("./%2F").unwrap_err().code(),
            "ERR_INVALID_FILE_URL_PATH"
        );
        assert_eq!(
            url_path_to_file_path("./%ff").unwrap_err().code(),
            "ERR_INVALID_FILE_URL_PATH"
        );
    }
}
