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
//! the module whose require started its body, and so on up to the
//! entry. A body can run more than once (a require after it threw runs
//! it again), and each run has its own parent, as each of Node's loads
//! makes a new `Module`: every run is a record, appended when the body
//! starts, of its module and of the run of the module whose require
//! started it (`__cjs_run_mod`, `__cjs_run_parent`; record 0 is the
//! entry), and `__cjs_cur` holds each module's latest run. A run's
//! parent is an earlier record, so the walk up always ends at the entry.

use std::fmt::Write;
use std::path::{Path, PathBuf};

/// The file table, the run tables and `__cjs_missing`, for a program
/// whose entry is the file `entry`, an absolute path (none for standard
/// input, which Node names `[stdin]`), and whose holder `h + 1` (an ES
/// module with `require` calls or a CommonJS module) is `paths[h]`. An
/// ES module's run is record 0, the entry's: tr walks no import chain.
pub(super) fn scaffold(entry: Option<&Path>, paths: &[PathBuf]) -> String {
    let entry = match entry {
        Some(p) => p.to_string_lossy().into_owned(),
        None => "[stdin]".to_string(),
    };
    let mut files = js_string(&entry);
    for p in paths {
        files.push_str(", ");
        files.push_str(&js_string(&p.to_string_lossy()));
    }
    let runs = vec!["0"; paths.len() + 1].join(", ");
    format!(
        "const __cjs_files: string[] = [{files}];
const __cjs_cur: number[] = [{runs}];
const __cjs_run_mod: number[] = [0];
const __cjs_run_parent: number[] = [0];
function __cjs_missing(__s: string, __from: number): any {{
  const __stack: string[] = [];
  let __r: number = __cjs_cur[__from];
  while (__r !== 0) {{
    __stack.push(__cjs_files[__cjs_run_mod[__r]]);
    __r = __cjs_run_parent[__r];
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
    )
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
