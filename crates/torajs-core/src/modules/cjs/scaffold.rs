//! The declarations each CommonJS module becomes.

use std::path::Path;

use super::Unit;
use super::missing::js_string;

/// Module `k`'s slot, state, init function and the empty wrapper its
/// body moves into; `path` is the module's file and `m` its holder
/// index. With `track`, the init function takes the holder whose
/// require calls it, and appends a run record when the body starts
/// ([`super::missing`]). A body that names
/// `__filename` or `__dirname` is handed the file's absolute path and
/// its directory as they were when the program was built.
pub(super) fn scaffold(k: usize, u: &Unit, track: bool, (path, m): (&Path, usize)) -> String {
    let module = if u.uses_module {
        format!(
            "{{ get exports(): any {{ return __cjs{k}_exports; }}, \
             set exports(__v: any) {{ __cjs{k}_exports = __v; }} }}"
        )
    } else {
        "undefined".to_string()
    };
    let (names, args) = filename_params(u, path);
    let call = if u.uses_this {
        format!("__cjs{k}_body.call(__e, __e, {module}{args})")
    } else {
        format!("__cjs{k}_body(__e, {module}{args})")
    };
    let (param, run) = if track {
        (
            "__from: number",
            format!(
                "\n  __cjs_run_mod.push({m});\n  __cjs_run_parent.push(__cjs_cur[__from]);\n  \
                 __cjs_cur[{m}] = __cjs_run_mod.length - 1;"
            ),
        )
    } else {
        ("", String::new())
    };
    format!(
        "let __cjs{k}_exports: any = undefined;
let __cjs{k}_state: number = 0;
function __cjs{k}_init({param}): any {{
  if (__cjs{k}_state !== 0) {{
    return __cjs{k}_exports;
  }}
  __cjs{k}_state = 1;{run}
  const __e: any = {{}};
  __cjs{k}_exports = __e;
  try {{
    {call};
  }} catch (__x) {{
    __cjs{k}_state = 0;
    __cjs{k}_exports = undefined;
    throw __x;
  }}
  __cjs{k}_state = 2;
  return __cjs{k}_exports;
}}
function __cjs{k}_body(exports: any, module: any{names}): any {{}}
"
    )
}

/// The wrapper's `__filename` / `__dirname` parameters and the matching
/// arguments, for a body that names either one; both empty otherwise.
fn filename_params(u: &Unit, path: &Path) -> (String, String) {
    let Some(written) = u.filename else {
        return (String::new(), String::new());
    };
    let ty = if written { "any" } else { "string" };
    let dir = path.parent().unwrap_or(path);
    (
        format!(", __filename: {ty}, __dirname: {ty}"),
        format!(
            ", {}, {}",
            js_string(&path.to_string_lossy()),
            js_string(&dir.to_string_lossy())
        ),
    )
}
