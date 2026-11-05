//! The built-in module functions whose body is TypeScript: a failure
//! is an `Error` carrying `code` / `path` / `syscall` / `errno`, the
//! object Node and Bun throw, which the language builds like any
//! program would. The runtime answers only the syscall's errno and the
//! libuv name and text of one (torajs-fs `access.rs`).
//!
//! A call of the runtime namespace method (`__torajs_fs.accessSync`,
//! what a call of the wrapper lowered to) that a program statement
//! reaches is rewritten to a call of the helper by name, and the
//! helpers are declared once, ahead of the program, only when such a
//! call is left. A helper's parameters past the path are optional, so
//! the call keeps its arguments as written.

use super::super::super::{Ast, Expr};
use super::{Shape, top_sites};
use crate::modules::load_builtin::{RESERVED_FS, RESERVED_FS_PROMISES};
use std::collections::HashSet;

/// Each runtime method a helper serves: its namespace, its name and
/// the helper. A helper's symbol is its name, so the `_ts_` infix keeps
/// every one off the runtime's `__torajs_fs_*` symbols: a helper named
/// like one calls itself.
const ROUTES: &[(&str, &str, &str)] = &[
    (RESERVED_FS, "accessSync", "__torajs_fs_ts_access_sync"),
    (RESERVED_FS_PROMISES, "access", "__torajs_fs_ts_access"),
];

/// `access(2)` answers an errno; the helper names it the way libuv
/// does, as `<CODE>: <text>, <syscall> '<path>'`, with the platform's
/// errno negated, and own properties land in Bun's order (Node's is
/// `errno, code, syscall, path`). An argument Node refuses before any
/// syscall throws Node's `ERR_*` error, the path checked before the mode as
/// Node's `getValidatedPath` is: a path holding a NUL, a mode
/// that is not a number, or one whose integer part is outside `0..=7`
/// (Node drops the fraction: `7.9` asks for `7`).
const HELPER_SRC: &str = r#"
function __torajs_fs_ts_error(__errno: number, __syscall: string, __path: string): Error {
  const __code: string = __torajs_fs.errnoCode(__errno);
  const __e = new Error(__code + ": " + __torajs_fs.errnoText(__errno) + ", " + __syscall + " '" + __path + "'");
  __e.code = __code;
  __e.path = __path;
  __e.syscall = __syscall;
  __e.errno = -__errno;
  return __e;
}

function __torajs_fs_ts_arg_error(__e: Error, __code: string): Error {
  __e.code = __code;
  return __e;
}

function __torajs_fs_ts_mode(__mode?: number): number {
  if (__mode === undefined || __mode === null) {
    return 0;
  }
  if (typeof __mode !== "number") {
    throw __torajs_fs_ts_arg_error(new TypeError("mode must be int32 or null/undefined"), "ERR_INVALID_ARG_TYPE");
  }
  if (!Number.isFinite(__mode)) {
    throw __torajs_fs_ts_arg_error(new RangeError("mode is out of range"), "ERR_OUT_OF_RANGE");
  }
  const __t: number = Math.trunc(__mode);
  if (__t < 0 || __t > 7) {
    throw __torajs_fs_ts_arg_error(new RangeError("mode is out of range: >= 0 && <= 7"), "ERR_OUT_OF_RANGE");
  }
  return __t;
}

function __torajs_fs_ts_nul_path(__path: string): Error {
  let __shown: string = __torajs_fs.inspectStr(__path);
  if (__shown.length > 128) {
    __shown = __shown.slice(0, 128) + "...";
  }
  const __m: string = "The argument 'path' must be a string, Uint8Array, or URL without null bytes. Received " + __shown;
  return __torajs_fs_ts_arg_error(new TypeError(__m), "ERR_INVALID_ARG_VALUE");
}

function __torajs_fs_ts_access_sync(__path: string, __mode?: number): void {
  if (__path.indexOf("\u0000") >= 0) {
    throw __torajs_fs_ts_nul_path(__path);
  }
  const __n: number = __torajs_fs.accessErrno(__path, __torajs_fs_ts_mode(__mode));
  if (__n < 0) {
    throw __torajs_fs_ts_nul_path(__path);
  }
  if (__n !== 0) {
    throw __torajs_fs_ts_error(__n, "access", __path);
  }
}

async function __torajs_fs_ts_access(__path: string, __mode?: number): Promise<void> {
  __torajs_fs_ts_access_sync(__path, __mode);
}
"#;

/// Rewrite every call of a self-hosted runtime method that a program
/// statement reaches, in place (the callee keeps its id, so side tables
/// keyed on it stay valid), and declare the helpers when one was
/// rewritten. A module copy no statement reaches keeps its calls.
pub(super) fn route_self_hosted(ast: &mut Ast) {
    let names: HashSet<String> = [RESERVED_FS, RESERVED_FS_PROMISES].map(String::from).into();
    let sites = top_sites(ast, &names);
    if sites.is_empty() {
        return;
    }
    let shape = Shape::of(ast);
    let mut any = false;
    for (site, ns) in sites {
        let Some(&member) = shape.member_of.get(&site) else {
            continue;
        };
        let Expr::Member { name, .. } = ast.get_expr(member) else {
            continue;
        };
        let route = ROUTES.iter().find(|(n, m, _)| *n == ns && m == name);
        let Some(&(_, _, helper)) = route.filter(|_| shape.callees.contains(&member)) else {
            continue;
        };
        ast.exprs[member.0 as usize] = Expr::Ident(helper.into());
        any = true;
    }
    if any {
        crate::parser::entry::synth::prepend_synth_source(ast, HELPER_SRC)
            .expect("fs helper parse");
    }
}
