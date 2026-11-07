//! CommonJS modules a literal `require` names.
//!
//! A module's body runs once, at the first `require` that reaches it,
//! and every `require` answers what the module's `module.exports` holds
//! then. Each CommonJS module `k` becomes three declarations at the
//! front of the program: the exports slot `__cjs<k>_exports`, the state
//! `__cjs<k>_state` (0 not evaluated, 1 evaluating, 2 evaluated) and
//! `__cjs<k>_init`, which evaluates the body once and answers the slot.
//! The body itself becomes the function `__cjs<k>_body(exports,
//! module)`, so its top-level declarations are its own and a top-level
//! `return` ends it, as in Node's module wrapper.
//!
//! - `require("<literal>")` is a call of the init function. A require
//!   met while the module is evaluating (a cycle) answers the slot as it
//!   stands; one met after the body threw evaluates it again (Node's
//!   `Module._load` drops a failed module from its cache).
//! - `module.exports` reads and writes the slot itself; `exports` is the
//!   object the slot starts with, so writing `module.exports` leaves the
//!   properties written through `exports` behind with that object. A
//!   body that names `module` otherwise is handed an object whose
//!   `exports` property is an accessor over the slot.
//! - top-level `this` is the object the slot starts with (the wrapper
//!   is called with it as the receiver).
//! - `__filename` and `__dirname` are wrapper parameters, as in Node,
//!   bound to the module file's absolute path and its directory as they
//!   were at build time (what `bun build --compile` bakes in as well).
//! - a `require` or `module` that some scope of the code binds (a
//!   parameter, a catch binding, a declaration) is that binding: only
//!   the references no scope binds are rewritten.
//!
//! The slot is `any`. A module whose code is sloppy (no `"use strict"`
//! directive) compiles only inside a program of the sloppy goal: the
//! goal is one bit of the whole program.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::ast::{Ast, Expr, ExprId, Stmt};

mod missing;

/// A literal `require` call: its arena index and its specifier.
pub(super) type Site = (usize, String);

/// The literal `require` calls among `exprs` whose `require` no scope
/// of the code binds (`stmts` are its statements): a function that
/// takes a `require` parameter, as a bundle's module wrapper does,
/// calls its own. `resolve_imports` reads the entry's sites before the
/// walk splices any module in.
pub(super) fn sites_in(ast: &Ast, exprs: Range<usize>, stmts: &[Stmt]) -> Vec<Site> {
    let found: Vec<(usize, ExprId, String)> = exprs
        .filter_map(|i| literal_require(ast, &ast.exprs[i]).map(|(c, s)| (i, c, s)))
        .collect();
    if found.is_empty() || imports(stmts, "require") {
        return Vec::new();
    }
    let free = free_sites(ast, stmts, "require");
    (found.into_iter())
        .filter(|(_, callee, _)| free.contains(callee))
        .map(|(i, _, spec)| (i, spec))
        .collect()
}

/// The callee and the specifier of a call `require("<literal>")`.
fn literal_require(ast: &Ast, e: &Expr) -> Option<(ExprId, String)> {
    let Expr::Call { callee, args } = e else {
        return None;
    };
    let [arg] = args.as_slice() else {
        return None;
    };
    match (&ast.exprs[callee.0 as usize], &ast.exprs[arg.0 as usize]) {
        (Expr::Ident(n), Expr::String(s)) if n == "require" => {
            s.as_str().map(|s| (*callee, s.to_string()))
        }
        _ => None,
    }
}

/// The references to `name` in `stmts` that no scope of theirs binds.
fn free_sites(ast: &Ast, stmts: &[Stmt], name: &str) -> HashSet<ExprId> {
    crate::ast::free_vars_write::free_sites_of_body(ast, stmts, name)
        .into_iter()
        .collect()
}

/// Does an import declaration among `stmts` bind `name`?
fn imports(stmts: &[Stmt], name: &str) -> bool {
    stmts.iter().any(|s| match s {
        Stmt::ImportDecl {
            default,
            namespace,
            named,
            ..
        } => {
            default.as_deref() == Some(name)
                || namespace.as_deref() == Some(name)
                || (named.iter()).any(|(n, alias)| alias.as_deref().unwrap_or(n) == name)
        }
        _ => false,
    })
}

struct Unit {
    body: Vec<Stmt>,
    uses_this: bool,
    uses_module: bool,
    /// whether the body names `__filename` or `__dirname`, and if so
    /// whether it assigns one of them
    filename: Option<bool>,
}

/// What a literal `require` call becomes: module `k`'s init call, or,
/// for a specifier that names no file, a throw where the call runs.
enum Target {
    Module(usize),
    Missing(String),
}

/// Load every CommonJS module the entry's `sites` reach, rewrite each
/// literal `require` into its module's init call, and declare the
/// modules at the front of the program. `files` gains each module file.
///
/// A require whose specifier names no file throws Node's
/// `MODULE_NOT_FOUND` error when it is called ([`missing`]); only then
/// does each init call carry the module that holds it (0 the entry,
/// `k + 1` module `k`), from which the error's `requireStack` is read.
pub(super) fn link(
    ast: &mut Ast,
    sites: Vec<Site>,
    base_dir: &Path,
    entry: Option<&Path>,
    conditions: &[&str],
    files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Result<(), String> {
    if sites.is_empty() {
        return Ok(());
    }
    let mut units: Vec<Unit> = Vec::new();
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut by_path: HashMap<PathBuf, usize> = HashMap::new();
    let mut calls: Vec<(usize, usize, Target)> = Vec::new();
    let mut todo: Vec<(PathBuf, usize, Vec<Site>)> = vec![(base_dir.to_path_buf(), 0, sites)];
    while let Some((dir, from, sites)) = todo.pop() {
        for (at, spec) in sites {
            let Some(path) = super::resolve_path::resolve_require(&dir, &spec, conditions)? else {
                calls.push((at, from, Target::Missing(spec)));
                continue;
            };
            let k = match by_path.get(&path) {
                Some(&k) => k,
                None => {
                    let k = units.len();
                    let (unit, own) = if path.extension().is_some_and(|e| e == "json") {
                        (load_json(ast, &path, k, files)?, Vec::new())
                    } else {
                        load(ast, &path, k, files)?
                    };
                    units.push(unit);
                    by_path.insert(path.clone(), k);
                    let own_dir = path.parent().unwrap_or(&dir).to_path_buf();
                    todo.push((own_dir, k + 1, own));
                    paths.push(path);
                    k
                }
            };
            calls.push((at, from, Target::Module(k)));
        }
    }
    let track = (calls.iter()).any(|(_, _, t)| matches!(t, Target::Missing(_)));
    for (at, from, target) in calls {
        let (name, mut args) = match target {
            Target::Module(k) => (format!("__cjs{k}_init"), Vec::new()),
            Target::Missing(spec) => (
                "__cjs_missing".to_string(),
                vec![ast.add_expr(Expr::String(spec.into()))],
            ),
        };
        if track {
            args.push(ast.add_expr(Expr::Number(from as f64)));
        }
        let callee = ast.add_expr(Expr::Ident(name));
        ast.exprs[at] = Expr::Call { callee, args };
    }
    let mut src: String = (units.iter().enumerate())
        .map(|(k, u)| scaffold(k, u, track, &paths[k]))
        .collect();
    if track {
        src.push_str(&missing::scaffold(entry, &paths)?);
    }
    let mut stmts = crate::parser::entry::synth::parse_synth_source(ast, &src)
        .map_err(|e| format!("CommonJS module scaffold parse: {e}"))?;
    for s in &mut stmts {
        if let Stmt::FnDecl { name, body, .. } = s
            && let Some(k) = (name.strip_prefix("__cjs"))
                .and_then(|r| r.strip_suffix("_body"))
                .and_then(|r| r.parse::<usize>().ok())
        {
            *body = std::mem::take(&mut units[k].body);
        }
    }
    ast.stmts.splice(0..0, stmts);
    Ok(())
}

/// The `.json` file `path` as module `k`: a body that sets the slot to
/// the parsed document, so every require answers that one value (Node's
/// JSON loader parses the file once, at the first require, and caches
/// the result as `module.exports`). The document is parsed at compile
/// time; an invalid one fails the build.
fn load_json(
    ast: &mut Ast,
    path: &Path,
    k: usize,
    files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Result<Unit, String> {
    let (src, doc) = super::load_json::read_document(path, "require")?;
    let value = super::load_json::literal(ast, &doc);
    let target = ast.add_expr(Expr::Ident(format!("__cjs{k}_exports")));
    let set = ast.add_expr(Expr::Assign { target, value });
    if !files.iter().any(|(p, _)| p == path) {
        files.push((path.to_path_buf(), src));
    }
    Ok(Unit {
        body: vec![Stmt::Expr(set)],
        uses_this: false,
        uses_module: false,
        filename: None,
    })
}

/// Read and parse the module file `path` as module `k`: its body, and
/// the literal `require` calls in it.
fn load(
    ast: &mut Ast,
    path: &Path,
    k: usize,
    files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Result<(Unit, Vec<Site>), String> {
    let src =
        std::fs::read_to_string(path).map_err(|e| format!("require {}: {e}", path.display()))?;
    let dialect = crate::parser::Dialect::of_path(path);
    // CommonJS code is Script code, which reads HTML-like comments
    let mut tokens = crate::lexer::tokenize_as(&src, true, dialect)
        .map_err(|e| format!("require {} lex: {e}", path.display()))?;
    let at = ast.exprs.len();
    let text = super::load_lib::text::Placed::new(ast, &src, &mut tokens, true);
    let parsed = text.parse(ast, &tokens, dialect);
    let strict = parsed
        .as_ref()
        .is_ok_and(|&off| ast.body_says_use_strict(&ast.stmts[off..]));
    let off = text
        .finish_as(ast, at, parsed, strict)
        .map_err(|e| format!("require {} parse: {e}", path.display()))?;
    let body: Vec<Stmt> = ast.stmts.drain(off..).collect();
    files.push((path.to_path_buf(), src.into_bytes()));
    if body
        .iter()
        .any(|s| matches!(s, Stmt::ImportDecl { .. } | Stmt::ExportDecl { .. }))
    {
        return Err(format!(
            "require {}: the file is an ES module; requiring one is not supported yet",
            path.display()
        ));
    }
    if !strict && !ast.sloppy_script_goal {
        return Err(format!(
            "require {}: a CommonJS module without a \"use strict\" directive is sloppy \
             code, which tr does not compile inside an ES module program yet",
            path.display()
        ));
    }
    let exprs = at..ast.exprs.len();
    if super::declaration::is_javascript(path) {
        (ast.declared_faces).javascript_source(exprs.clone());
    } else {
        (ast.declared_faces).typescript_source(exprs.clone(), &ast.exprs, &body);
    }
    crate::ast::rewrite_class_expr_self_names_in(ast, &body);
    if let Some(msg) = crate::ast::early_label_errors_in(&body, &ast.exprs[at..]) {
        return Err(format!("require {} parse: {msg}", path.display()));
    }
    let slot = format!("__cjs{k}_exports");
    // a `module` some scope of the body binds (a bundle's module
    // wrapper's parameter, say) is that binding, not this module's
    let mut free = free_sites(ast, &body, "module");
    for i in exprs.clone() {
        if let Expr::Member { obj, name } = &ast.exprs[i]
            && name == "exports"
            && free.remove(obj)
        {
            ast.exprs[i] = Expr::Ident(slot.clone());
        }
    }
    let uses_module = !free.is_empty();
    let uses_this = ast.exprs[exprs.clone()]
        .iter()
        .any(|e| matches!(e, Expr::This));
    let filename = filename_use(ast, exprs.clone(), &body);
    let sites = sites_in(ast, exprs, &body);
    Ok((
        Unit {
            body,
            uses_this,
            uses_module,
            filename,
        },
        sites,
    ))
}

/// Whether the body (`stmts`, whose expressions are `exprs`) names a
/// `__filename` or `__dirname` no scope of it binds, and if so whether
/// it assigns one: the wrapper's parameters are then `any` rather than
/// `string`, as Node's are ordinary parameters.
fn filename_use(ast: &Ast, exprs: Range<usize>, stmts: &[Stmt]) -> Option<bool> {
    let mut free = free_sites(ast, stmts, "__filename");
    free.extend(free_sites(ast, stmts, "__dirname"));
    if free.is_empty() {
        return None;
    }
    Some(ast.exprs[exprs].iter().any(|e| match e {
        Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => free.contains(target),
        _ => false,
    }))
}

/// Module `k`'s slot, state, init function and the empty wrapper its
/// body moves into; `path` is the module's file. With `track`, the init
/// function takes the module whose require calls it and records it as
/// the module's parent when the body starts. A body that names
/// `__filename` or `__dirname` is handed the file's absolute path and
/// its directory as they were when the program was built.
fn scaffold(k: usize, u: &Unit, track: bool, path: &Path) -> String {
    let module = if u.uses_module {
        format!(
            "{{ get exports(): any {{ return __cjs{k}_exports; }}, \
             set exports(__v: any) {{ __cjs{k}_exports = __v; }} }}"
        )
    } else {
        "undefined".to_string()
    };
    let (names, args) = match u.filename {
        Some(written) => {
            let ty = if written { "any" } else { "string" };
            let dir = path.parent().unwrap_or(path);
            (
                format!(", __filename: {ty}, __dirname: {ty}"),
                format!(
                    ", {}, {}",
                    missing::js_string(&path.to_string_lossy()),
                    missing::js_string(&dir.to_string_lossy())
                ),
            )
        }
        None => (String::new(), String::new()),
    };
    let call = if u.uses_this {
        format!("__cjs{k}_body.call(__e, __e, {module}{args})")
    } else {
        format!("__cjs{k}_body(__e, {module}{args})")
    };
    let (param, parent) = if track {
        (
            "__from: number",
            format!("\n  __cjs_parent[{}] = __from;", k + 1),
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
  __cjs{k}_state = 1;{parent}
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

#[cfg(test)]
#[path = "cjs_tests.rs"]
mod tests;
