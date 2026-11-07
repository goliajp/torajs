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
//!
//! The slot is `any`. A module whose code is sloppy (no `"use strict"`
//! directive) compiles only inside a program of the sloppy goal: the
//! goal is one bit of the whole program.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::ast::{Ast, Expr, ExprId, Stmt};

/// A literal `require` call: its arena index and its specifier.
pub(super) type Site = (usize, String);

/// The literal `require` calls among `exprs`, none when the code
/// declares `require` itself (`stmts` are its statements).
pub(super) fn sites_in(ast: &Ast, exprs: Range<usize>, stmts: &[Stmt]) -> Vec<Site> {
    let found: Vec<Site> = exprs
        .filter_map(|i| literal_require(ast, &ast.exprs[i]).map(|s| (i, s)))
        .collect();
    if found.is_empty() || declares(stmts, "require") {
        return Vec::new();
    }
    found
}

fn literal_require(ast: &Ast, e: &Expr) -> Option<String> {
    let Expr::Call { callee, args } = e else {
        return None;
    };
    let [arg] = args.as_slice() else {
        return None;
    };
    match (&ast.exprs[callee.0 as usize], &ast.exprs[arg.0 as usize]) {
        (Expr::Ident(n), Expr::String(s)) if n == "require" => s.as_str().map(str::to_string),
        _ => None,
    }
}

fn declares(stmts: &[Stmt], name: &str) -> bool {
    let mut names = HashSet::new();
    crate::ast::delete_bare_name::collect_declared_names(stmts, &mut names);
    names.contains(name)
}

struct Unit {
    body: Vec<Stmt>,
    uses_this: bool,
    uses_module: bool,
}

/// Load every CommonJS module the entry's `sites` reach, rewrite each
/// literal `require` into its module's init call, and declare the
/// modules at the front of the program. `files` gains each module file.
pub(super) fn link(
    ast: &mut Ast,
    sites: Vec<Site>,
    base_dir: &Path,
    conditions: &[&str],
    files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Result<(), String> {
    let mut units: Vec<Unit> = Vec::new();
    let mut by_path: HashMap<PathBuf, usize> = HashMap::new();
    let mut todo: Vec<(PathBuf, Vec<Site>)> = vec![(base_dir.to_path_buf(), sites)];
    while let Some((dir, sites)) = todo.pop() {
        for (at, spec) in sites {
            let path = super::resolve_path::resolve_require(&dir, &spec, conditions)?;
            let k = match by_path.get(&path) {
                Some(&k) => k,
                None => {
                    let k = units.len();
                    let (unit, own) = load(ast, &path, k, files)?;
                    units.push(unit);
                    by_path.insert(path.clone(), k);
                    let own_dir = path.parent().unwrap_or(&dir).to_path_buf();
                    todo.push((own_dir, own));
                    k
                }
            };
            let callee = ast.add_expr(Expr::Ident(format!("__cjs{k}_init")));
            ast.exprs[at] = Expr::Call {
                callee,
                args: Vec::new(),
            };
        }
    }
    let src: String = (units.iter().enumerate())
        .map(|(k, u)| scaffold(k, u))
        .collect();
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
    let mut rewritten: HashSet<usize> = HashSet::new();
    if !declares(&body, "module") {
        for i in exprs.clone() {
            if let Expr::Member { obj, name } = &ast.exprs[i]
                && name == "exports"
                && is_ident(ast, *obj, "module")
            {
                rewritten.insert(obj.0 as usize);
                ast.exprs[i] = Expr::Ident(slot.clone());
            }
        }
    }
    let uses_module = exprs.clone().any(|i| {
        !rewritten.contains(&i) && matches!(&ast.exprs[i], Expr::Ident(n) if n == "module")
    });
    let uses_this = ast.exprs[exprs.clone()]
        .iter()
        .any(|e| matches!(e, Expr::This));
    let sites = sites_in(ast, exprs, &body);
    Ok((
        Unit {
            body,
            uses_this,
            uses_module,
        },
        sites,
    ))
}

fn is_ident(ast: &Ast, e: ExprId, name: &str) -> bool {
    matches!(&ast.exprs[e.0 as usize], Expr::Ident(n) if n == name)
}

/// Module `k`'s slot, state, init function and the empty wrapper its
/// body moves into.
fn scaffold(k: usize, u: &Unit) -> String {
    let module = if u.uses_module {
        format!(
            "{{ get exports(): any {{ return __cjs{k}_exports; }}, \
             set exports(__v: any) {{ __cjs{k}_exports = __v; }} }}"
        )
    } else {
        "undefined".to_string()
    };
    let call = if u.uses_this {
        format!("__cjs{k}_body.call(__e, __e, {module})")
    } else {
        format!("__cjs{k}_body(__e, {module})")
    };
    format!(
        "let __cjs{k}_exports: any = undefined;
let __cjs{k}_state: number = 0;
function __cjs{k}_init(): any {{
  if (__cjs{k}_state !== 0) {{
    return __cjs{k}_exports;
  }}
  __cjs{k}_state = 1;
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
function __cjs{k}_body(exports: any, module: any): any {{}}
"
    )
}
