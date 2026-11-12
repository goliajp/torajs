//! `require(<expr>)`: a require whose argument is not a string literal.
//!
//! tr has no module loader at run time, so such a require can answer
//! only a module the program was built with. Which requests it may
//! name is settled at build time: every request a literal `require`
//! anywhere in the program makes, and every string literal of the code
//! holding the call that may name a request ([`super::flow`]) and
//! resolves, from that code's directory, to a file (the same posture
//! `import()` of a non-literal takes, see `dyn_import`). A literal whose file does not load (a
//! parse error, or an ES module no literal require names, which the
//! walk never linked) is still a request: the require throws the reason
//! when it names it, and the program builds as it did without it. A
//! literal `require` of a file that does not load (`load::Failure`) is
//! such a call as well, so it throws only when it runs (a `typeof
//! require` test may guard it): a `SyntaxError` for code Node would not
//! parse, an `Error` for code tr does not compile yet.
//!
//! The call becomes `__cjs_require(<expr>, from)`, which does what
//! Node's `require` does with its argument before it looks for a file:
//! a value that is not a string throws `ERR_INVALID_ARG_TYPE`, the
//! empty string `ERR_INVALID_ARG_VALUE`, and a built-in module's name
//! throws that tr does not support requiring one yet (Node answers
//! the built-in before any file). Then the argument's request key is
//! looked up: a relative or absolute path is joined to the requiring
//! module's directory and normalized as Node's `path.resolve` does (so
//! `"./lib/../a"` and `__dirname + "/a"` name the request `"./a"`
//! names), and a package name is keyed by the requiring module, as the
//! `node_modules` it searches depend on where that module is. A key
//! the table holds calls that module's init function, as the literal
//! require does; any other throws the literal miss's
//! `MODULE_NOT_FOUND` error with its `requireStack`.

use std::path::Path;

use super::missing::js_string;

/// What a request key answers: module `k`, ES module `e`
/// ([`super::require_esm`]), or the reason its file did not load.
pub(super) enum Arm {
    Module(usize),
    Esm(usize),
    Fails(super::load::Failure),
}

/// Whether Node reads the request `spec` as a path: relative to the
/// requiring module's directory, or absolute.
pub(super) fn is_path(spec: &str) -> bool {
    spec == "."
        || spec == ".."
        || spec.starts_with("./")
        || spec.starts_with("../")
        || spec.starts_with('/')
}

/// The key under which the request `spec`, made by the module `from`
/// (0 the entry, `k + 1` module `k`) whose directory is `dir`, is
/// looked up; none for a string that names no package either.
/// `__cjs_key` in [`scaffold`] computes the same key at run time.
pub(super) fn request_key(dir: &Path, from: usize, spec: &str) -> Option<String> {
    if is_path(spec) {
        return Some(normalize(&dir.to_string_lossy(), spec));
    }
    let package = !spec.is_empty()
        && (spec.chars()).all(|c| c.is_ascii_alphanumeric() || "@._/~#-".contains(c))
        && !torajs_resolve::is_builtin_without_scheme(spec);
    package.then(|| format!("{from}:{spec}"))
}

/// `spec` joined to the directory `dir` (unless it is absolute), with
/// empty and `.` segments dropped and each `..` taking off the segment
/// before it; a trailing `/` stays, as Node resolves `"./a/"` as a
/// directory only.
fn normalize(dir: &str, spec: &str) -> String {
    let whole = if spec.starts_with('/') {
        spec.to_string()
    } else {
        format!("{dir}/{spec}")
    };
    let mut out: Vec<&str> = Vec::new();
    for p in whole.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            p => out.push(p),
        }
    }
    let mut key = format!("/{}", out.join("/"));
    if spec.ends_with('/') && key != "/" {
        key.push('/');
    }
    key
}

/// The directory table, the built-in names and `__cjs_require`, which
/// looks a request up in `table`; `dirs[from]` is the directory of the
/// holder `from`, and `esm[e]` the call that answers ES module `e`.
pub(super) fn scaffold(
    table: &[(String, Arm)],
    dirs: &[std::path::PathBuf],
    esm: &[String],
) -> String {
    let dirs: Vec<String> = (dirs.iter())
        .map(|d| js_string(&d.to_string_lossy()))
        .collect();
    let builtins: Vec<String> = (torajs_resolve::BUILTINS.iter())
        .map(|b| js_string(b))
        .collect();
    let mut arms = String::new();
    for (key, arm) in table {
        let then = match arm {
            Arm::Module(k) => format!("return __cjs{k}_init(__from);"),
            Arm::Esm(e) => format!("return {};", esm[*e]),
            Arm::Fails(f) => {
                let ctor = if f.syntax { "SyntaxError" } else { "Error" };
                format!("throw new {ctor}({});", js_string(&f.why))
            }
        };
        arms.push_str(&format!(
            "  if (__k === {}) {{\n    {then}\n  }}\n",
            js_string(key)
        ));
    }
    format!(
        "const __cjs_dirs: string[] = [{}];
const __cjs_builtins: string[] = [{}];
function __cjs_received(__v: any): string {{
  if (__v === undefined || __v === null) {{
    return \"\" + __v;
  }}
  if (typeof __v === \"function\") {{
    return \"function \" + __v.name;
  }}
  if (typeof __v === \"object\") {{
    if (__v.constructor && __v.constructor.name) {{
      return \"an instance of \" + __v.constructor.name;
    }}
    return \"type object\";
  }}
  let __s: string = typeof __v === \"bigint\" ? String(__v) + \"n\" : String(__v);
  if (__s.length > 28) {{
    __s = __s.slice(0, 25) + \"...\";
  }}
  return \"type \" + typeof __v + \" (\" + __s + \")\";
}}
function __cjs_key(__dir: string, __s: string): string {{
  const __whole: string = __s.startsWith(\"/\") ? __s : __dir + \"/\" + __s;
  const __out: string[] = [];
  for (const __p of __whole.split(\"/\")) {{
    if (__p === \"..\") {{
      __out.pop();
    }} else if (__p !== \"\" && __p !== \".\") {{
      __out.push(__p);
    }}
  }}
  let __key: string = \"/\" + __out.join(\"/\");
  if (__s.endsWith(\"/\") && __key !== \"/\") {{
    __key = __key + \"/\";
  }}
  return __key;
}}
function __cjs_require(__spec: any, __from: number): any {{
  if (typeof __spec !== \"string\") {{
    const __x: any = new TypeError(
      \"The \\\"id\\\" argument must be of type string. Received \" + __cjs_received(__spec),
    );
    __x.code = \"ERR_INVALID_ARG_TYPE\";
    throw __x;
  }}
  const __s: string = String(__spec);
  if (__s === \"\") {{
    const __x: any = new TypeError(\"The argument 'id' must be a non-empty string. Received ''\");
    __x.code = \"ERR_INVALID_ARG_VALUE\";
    throw __x;
  }}
  if (__s.startsWith(\"node:\") || __cjs_builtins.includes(__s)) {{
    throw new Error(\"require \" + __s + \": require of a built-in module is not supported yet\");
  }}
  const __path: boolean = __s === \".\" || __s === \"..\" || __s.startsWith(\"./\") ||
    __s.startsWith(\"../\") || __s.startsWith(\"/\");
  const __k: string = __path ? __cjs_key(__cjs_dirs[__from], __s) : __from + \":\" + __s;
{arms}  return __cjs_missing(__s, __from);
}}
",
        dirs.join(", "),
        builtins.join(", "),
    )
}

#[cfg(test)]
mod tests {
    use super::{normalize, request_key};
    use std::path::Path;

    #[test]
    fn a_path_request_is_keyed_by_where_it_points() {
        assert_eq!(normalize("/a/b", "./c.cjs"), "/a/b/c.cjs");
        assert_eq!(normalize("/a/b", "./x/../c.cjs"), "/a/b/c.cjs");
        assert_eq!(normalize("/a/b", "../../../c"), "/c");
        assert_eq!(normalize("/a/b", "/a//b/./c"), "/a/b/c");
        assert_eq!(normalize("/a/b", "./lib/"), "/a/b/lib/");
        assert_eq!(normalize("/a/b", ".."), "/a");
        assert_eq!(normalize("/", "../"), "/");
    }

    #[test]
    fn a_package_request_is_keyed_by_the_requiring_module() {
        let d = Path::new("/a");
        assert_eq!(request_key(d, 2, "pkg/sub").as_deref(), Some("2:pkg/sub"));
        assert_eq!(request_key(d, 0, "@s/p").as_deref(), Some("0:@s/p"));
        assert_eq!(request_key(d, 0, "two words"), None);
        assert_eq!(request_key(d, 0, "fs"), None);
        assert_eq!(request_key(d, 0, ""), None);
    }
}
