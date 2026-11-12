//! Reading a CommonJS module file into the program's arena.

use std::ops::Range;
use std::path::{Path, PathBuf};

use super::{Sites, Unit, free_sites, sites_in};
use crate::ast::{Ast, Expr, Stmt};

/// The file `path` as module `k`: a `.json` document or a module of
/// code, and the `require` calls in it; none when the file is an ES
/// module ([`super::require_esm`]).
pub(super) fn unit(
    ast: &mut Ast,
    path: &Path,
    k: usize,
    files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Result<Option<(Unit, Sites)>, String> {
    if path.extension().is_some_and(|e| e == "json") {
        Ok(Some((load_json(ast, path, k, files)?, Sites::default())))
    } else {
        load(ast, path, k, files)
    }
}

/// Whether the file `path` is an ES module by its extension alone, as
/// Node reads `.mjs` (and Bun `.mts`) whatever the code holds.
pub(super) fn es_module_by_name(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "mjs" || e == "mts")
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
    let (src, doc) = crate::modules::load_json::read_document(path, "require")?;
    let value = crate::modules::load_json::literal(ast, &doc);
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
/// the `require` calls in it; none for an ES module.
fn load(
    ast: &mut Ast,
    path: &Path,
    k: usize,
    files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Result<Option<(Unit, Sites)>, String> {
    let Some((at, body)) = parse_module(ast, path, files)? else {
        return Ok(None);
    };
    let exprs = at..ast.exprs.len();
    if crate::modules::declaration::is_javascript(path) {
        (ast.declared_faces).javascript_source(exprs.clone());
    } else {
        (ast.declared_faces).typescript_source(exprs.clone(), &ast.exprs, &body);
    }
    crate::ast::rewrite_class_expr_self_names_in(ast, &body);
    if let Some(msg) = crate::ast::early_label_errors_in(&body, &ast.exprs[at..]) {
        return Err(format!("require {} parse: {msg}", path.display()));
    }
    let uses_module = rewrite_module_exports(ast, exprs.clone(), &body, k);
    let uses_this = ast.exprs[exprs.clone()]
        .iter()
        .any(|e| matches!(e, Expr::This));
    let filename = filename_use(ast, exprs.clone(), &body);
    let sites = sites_in(ast, exprs, &body);
    Ok(Some((
        Unit {
            body,
            uses_this,
            uses_module,
            filename,
        },
        sites,
    )))
}

/// Why a module file does not load: what its require throws, and
/// whether Node throws it as a `SyntaxError`.
#[derive(Clone)]
pub(super) struct Failure {
    pub(super) why: String,
    pub(super) syntax: bool,
}

impl From<String> for Failure {
    fn from(why: String) -> Self {
        Failure { why, syntax: false }
    }
}

impl From<Failure> for String {
    fn from(f: Failure) -> Self {
        f.why
    }
}

/// Read, lex and parse the module file `path` as Script code, taking
/// its statements out of the program: the arena index its expressions
/// start at, and its body; none when the file is an ES module, by its
/// name or (a file not named as CommonJS) by an import or export
/// declaration in it. Sloppy code in a program that is not of the
/// sloppy goal fails the require, as does a lex or parse error and an
/// import or export declaration in a `.cjs` / `.cts` file, both
/// `SyntaxError`s in Node.
pub(super) fn parse_module(
    ast: &mut Ast,
    path: &Path,
    files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Result<Option<(usize, Vec<Stmt>)>, Failure> {
    let syntax = |why: String| Failure { why, syntax: true };
    if es_module_by_name(path) {
        return Ok(None);
    }
    let src =
        std::fs::read_to_string(path).map_err(|e| format!("require {}: {e}", path.display()))?;
    let dialect = crate::parser::Dialect::of_path(path);
    // CommonJS code is Script code, which reads HTML-like comments
    let mut tokens = crate::lexer::tokenize_as(&src, true, dialect)
        .map_err(|e| syntax(format!("require {} lex: {e}", path.display())))?;
    let at = ast.exprs.len();
    let text = crate::modules::load_lib::text::Placed::new(ast, &src, &mut tokens, true);
    let parsed = text.parse(ast, &tokens, dialect);
    let strict = parsed
        .as_ref()
        .is_ok_and(|&off| ast.body_says_use_strict(&ast.stmts[off..]));
    let off = text
        .finish_as(ast, at, parsed, strict)
        .map_err(|e| syntax(format!("require {} parse: {e}", path.display())))?;
    let mut body: Vec<Stmt> = ast.stmts.drain(off..).collect();
    let module_decl = |s: &&Stmt| matches!(s, Stmt::ImportDecl { .. } | Stmt::ExportDecl { .. });
    // only TypeScript's CommonJS form has types to erase; in a `.cjs`
    // file an `import type` is the SyntaxError Node reports
    if path.extension().is_some_and(|e| e == "cts") {
        body = erase_type_only(body);
    }
    match body.iter().find(module_decl) {
        Some(_) if !super::esm_import::is_commonjs(path) => return Ok(None),
        Some(Stmt::ImportDecl { .. }) => {
            return Err(syntax(
                "Cannot use import statement outside a module".into(),
            ));
        }
        Some(_) => return Err(syntax("Unexpected token 'export'".into())),
        None => {}
    }
    files.push((path.to_path_buf(), src.into_bytes()));
    if !strict && !ast.sloppy_script_goal {
        return Err(Failure::from(format!(
            "require {}: a CommonJS module without a \"use strict\" directive is sloppy \
             code, which tr does not compile inside an ES module program yet",
            path.display()
        )));
    }
    Ok(Some((at, body)))
}

/// Rewrite each `module.exports` in the body (`stmts`, whose expressions
/// are `exprs`) into module `k`'s slot; whether the body still names
/// `module` otherwise.
fn rewrite_module_exports(ast: &mut Ast, exprs: Range<usize>, stmts: &[Stmt], k: usize) -> bool {
    let slot = format!("__cjs{k}_exports");
    // a `module` some scope of the body binds (a bundle's module
    // wrapper's parameter, say) is that binding, not this module's
    let mut free = free_sites(ast, stmts, "module");
    for i in exprs {
        if let Expr::Member { obj, name } = &ast.exprs[i]
            && name == "exports"
            && free.remove(obj)
        {
            ast.exprs[i] = Expr::Ident(slot.clone());
        }
    }
    !free.is_empty()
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

/// The body without the import and export declarations a `.cts` file
/// may hold that type stripping erases whole (`import type`, `export
/// type { … }`, `export interface`): they are no module syntax at run
/// time, and an exported type declaration stays as the declaration. A
/// clause whose every name is marked `type` (`import { type T } from`)
/// is not erased: Node strips the names and keeps the empty clause,
/// which is the SyntaxError a CommonJS file's import is.
fn erase_type_only(body: Vec<Stmt>) -> Vec<Stmt> {
    let mut out = Vec::with_capacity(body.len());
    for s in body {
        match s {
            Stmt::ImportDecl {
                type_only: true, ..
            }
            | Stmt::ExportDecl {
                type_only: true, ..
            } => {}
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } if declares_type(&inner) => out.push(*inner),
            s => out.push(s),
        }
    }
    out
}

/// A type, an ambient declaration, or the empty statement an overload
/// signature parses to.
fn declares_type(s: &Stmt) -> bool {
    match s {
        Stmt::TypeDecl { .. } | Stmt::AmbientDecl { .. } => true,
        Stmt::Block(b) => b.is_empty(),
        _ => false,
    }
}
