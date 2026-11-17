//! Module / export desugar passes (chunk 429), extracted verbatim
//! from ast.rs:
//! - rename_user_main — user `function main()` → `__user_main` so it
//!   doesn't collide with the synthesized OS-entry `main`
//! - unwrap_exports — flatten `export <decl>` wrappers (K.1)
//! - lower_builtin_wrapper_calls — a direct call of a built-in
//!   module's export lowers to the runtime helper (`builtin_calls`)
//! - inject_process — the global `process` read as a value
//!
//! Re-exported from `crate::ast` so torajs-cli callers keep the
//! canonical `ast::rename_user_main` / `ast::unwrap_exports` paths.

mod builtin_calls;
mod inject_process;

pub use builtin_calls::lower_builtin_wrapper_calls;
pub use inject_process::inject_process;

use super::*;

/// Phase L.2 — rewrite each `async function f(args): T { body }` into
/// a regular FnDecl returning `Promise<T>` whose body wraps the
/// original return values in a Promise:
///
///   function f(args): Promise<T> {
///     let __async_p = new Promise(<default T>);
///     <body, with each `return e;` rewritten to `__async_p.do_resolve(e); return __async_p;`>
///     return __async_p;
///   }
///
/// MVP scope:
///   - `Promise` must be the user-declared L.1 class (or any class
///     with `do_resolve(v: T): void`); we don't synthesize one here.
///   - `await e` is already lowered to `e.value` at parse time, so
///     this pass doesn't need to touch it.
///   - The original return type annotation IS required (no inference).
///
/// T-19.m (v0.5.0) — rename a user-declared `function main()` to
/// `__user_main` so it doesn't collide with the synthesized OS-entry
/// `main` (i32 return, top-level statements as body) that ssa_lower
/// emits unconditionally. Both would otherwise end up in the same
/// module under the symbol `main`, with mismatched return types
/// (the user's i64-returning body vs the entry's required i32).
///
/// Walks `ast.stmts` for any FnDecl with `name == "main"`, renames
/// it AND rewrites every Call/Ident reference in the program. Idents
/// in nested expression positions (object methods, struct fields,
/// import aliases) are intentionally left alone — only bare-name
/// callees and ident references count. After this pass, any user
/// code that called `main()` calls `__user_main()` with identical
/// semantics; the synthesized OS-entry retains the `main` symbol.
pub fn rename_user_main(ast: &mut Ast) {
    let has_user_main = ast
        .stmts
        .iter()
        .any(|s| matches!(s, Stmt::FnDecl { name, .. } if name == "main"));
    if !has_user_main {
        return;
    }
    /* Rename FnDecl. */
    for s in ast.stmts.iter_mut() {
        if let Stmt::FnDecl { name, .. } = s
            && name == "main"
        {
            *name = "__user_main".into();
        }
    }
    /* Rewrite every Expr::Ident("main") in the expression arena —
     * call sites resolve via Ident, so this catches both `main()`
     * and `let f = main; f()`. Member expressions like `obj.main`
     * stay untouched; their `.main` is a struct field name, not
     * a top-level fn. */
    let n = ast.exprs.len();
    for i in 0..n {
        if let Expr::Ident(ref mut name) = ast.exprs[i]
            && name == "main"
        {
            *name = "__user_main".into();
        }
    }
    /* Update async_fns side-table — `desugar_async` consults this
     * and would fail to find the renamed fn otherwise. */
    if ast.async_fns.remove("main") {
        ast.async_fns.insert("__user_main".into());
    }
}

/// K.1 single-file desugar — strip every `Stmt::ExportDecl { inner }`
/// wrapper, replacing it in-place with `inner` so downstream check.rs
/// / ssa_lower see the wrapped FnDecl / TypeDecl / LetDecl as a normal
/// top-level declaration. `Stmt::ImportDecl` and the bare named-export
/// (`export { a, b }`) form are left as-is — they're parse-only at K.1
/// and will be picked up by K.2's cross-file symbol table pass.
pub fn unwrap_exports(ast: &mut Ast) {
    let mut new_stmts: Vec<Stmt> = Vec::with_capacity(ast.stmts.len());
    for s in std::mem::take(&mut ast.stmts) {
        super::regex_reinit::note_entry_export(ast, &s);
        match s {
            Stmt::ExportDecl {
                inner: Some(boxed), ..
            } => new_stmts.push(*boxed),
            // §16.2.1.6.1 — `export default <expr>` evaluates the
            // expression when the module does. The entry has no
            // importer to read the binding; the evaluation (and its
            // throw) still happens, in statement order.
            Stmt::ExportDecl {
                inner: None,
                default_expr: Some(eid),
                ..
            } => new_stmts.push(Stmt::Expr(eid)),
            other => new_stmts.push(other),
        }
    }
    ast.stmts = new_stmts;
}
