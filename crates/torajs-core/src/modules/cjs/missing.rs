//! A literal `require` whose specifier names no file.
//!
//! Node resolves a `require` when it is called, so a program whose
//! optional dependency is absent runs as long as that require is not
//! reached, or its error is caught. Such a require becomes a call of
//! `__cjs_missing(spec, from)`, which throws what Node's
//! `Module._resolveFilename` throws: an `Error` whose message is
//! `Cannot find module '<spec>'` followed by the require stack, with
//! the own properties `code` (`"MODULE_NOT_FOUND"`) and `requireStack`.
//! The stack is the requiring module's absolute path, then the path of
//! the module that first loaded it, and so on up to the entry; a
//! module's parent is the one whose require started its body, recorded
//! by its init function (`__cjs_parent`).

use std::fmt::Write;
use std::path::{Path, PathBuf};

/// The file table, the parent table and `__cjs_missing`, for a program
/// whose entry is `entry` (none for standard input, which Node names
/// `[stdin]`) and whose CommonJS module `k` is `paths[k]`.
pub(super) fn scaffold(entry: Option<&Path>, paths: &[PathBuf]) -> Result<String, String> {
    let entry = match entry {
        Some(p) => p
            .canonicalize()
            .map_err(|e| format!("canonicalize {}: {e}", p.display()))?
            .to_string_lossy()
            .into_owned(),
        None => "[stdin]".to_string(),
    };
    let mut files = js_string(&entry);
    for p in paths {
        files.push_str(", ");
        files.push_str(&js_string(&p.to_string_lossy()));
    }
    let parents = vec!["0"; paths.len() + 1].join(", ");
    Ok(format!(
        "const __cjs_files: string[] = [{files}];
const __cjs_parent: number[] = [{parents}];
function __cjs_missing(__s: string, __from: number): any {{
  const __stack: string[] = [];
  let __m: number = __from;
  while (__m !== 0) {{
    __stack.push(__cjs_files[__m]);
    __m = __cjs_parent[__m];
  }}
  __stack.push(__cjs_files[0]);
  const __x: any = new Error(
    \"Cannot find module '\" + __s + \"'\\nRequire stack:\\n- \" + __stack.join(\"\\n- \"),
  );
  __x.code = \"MODULE_NOT_FOUND\";
  __x.requireStack = __stack;
  throw __x;
}}
"
    ))
}

/// `s` as a double-quoted JavaScript string literal.
pub(super) fn js_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c < ' ' || c == '\u{2028}' || c == '\u{2029}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::js_string;

    #[test]
    fn a_path_reads_back_as_written() {
        assert_eq!(js_string("/a b/c.cjs"), r#""/a b/c.cjs""#);
        assert_eq!(js_string("x\"y\\z"), r#""x\"y\\z""#);
        assert_eq!(js_string("a\nb\u{2028}"), "\"a\\u000ab\\u2028\"");
    }
}
