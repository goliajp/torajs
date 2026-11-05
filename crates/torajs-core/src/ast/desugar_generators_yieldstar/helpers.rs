//! The per-step helpers a `yield*` delegation loop calls, parsed from
//! TS source and injected once per program whose generators delegate.
//!
//! `__ys_method` picks the round's method by how the delegating yield
//! was resumed (§27.5.3.2 step 7): the `next` read once up front, or
//! `throw` / `return` read off the iterator only then. `__ys_step` is
//! the whole sync round on top of it: a missing `throw` closes the
//! iterator (`__gfor_close`, §7.4.9 on a normal completion) before the
//! TypeError, a missing `return` answers `null` (no step is null: the
//! loop completes the generator with the received value), the method
//! is called with the one received argument, and a non-object result
//! is a TypeError. The async loop calls `__ys_method` only: its
//! missing-`throw` close and its step are awaited through the
//! machine's own suspend.
//!
//! One copy per program rather than the same statements in every
//! delegating machine: a machine's statements are lowered, optimized
//! and emitted per machine, and every local among them is a field of
//! the machine.

use super::super::{Ast, Stmt};

const METHOD_SRC: &str = r#"
function __ys_method(__it: any, __next: any, __kind: number): any {
  if (__kind === 1) { return __it.throw; }
  if (__kind === 2) { return __it.return; }
  return __next;
}
"#;

const STEP_SRC: &str = r#"
function __ys_step(__it: any, __next: any, __recv: any, __kind: number): any {
  const __f: any = __ys_method(__it, __next, __kind);
  if (__f == null && __kind !== 0) {
    if (__kind === 2) { return null; }
    __gfor_close(__it, false);
    throw new TypeError("the delegated iterator does not have a throw method");
  }
  const __r: any = __f.call(__it, __recv);
  if (__r == null || (typeof __r !== "object" && typeof __r !== "function")) { throw new TypeError("delegated iterator step is not an object"); }
  return __r;
}
"#;

/// The method helper's name, called by the async loop.
pub(in crate::ast) const METHOD_FN: &str = "__ys_method";
/// The sync round's helper.
pub(in crate::ast) const STEP_FN: &str = "__ys_step";

/// Put the helpers in the tree when some generator delegates: the
/// method helper for any `yield*`, the sync step for a sync one. Runs
/// only for a program with a generator, once every machine is a
/// top-level `function*`; a program whose generators do not delegate
/// has their bodies walked once and gets nothing.
pub(in crate::ast) fn inject_yieldstar_helpers(ast: &mut Ast) {
    let (mut any, mut sync) = (false, false);
    for s in &ast.stmts {
        if let Stmt::FnDecl {
            is_generator: true,
            body,
            ..
        } = s
        {
            for b in body {
                scan(b, &mut any, &mut sync);
            }
        }
    }
    let present = |ast: &Ast, name: &str| {
        (ast.stmts.iter()).any(|s| matches!(s, Stmt::FnDecl { name: n, .. } if n == name))
    };
    if any && !present(ast, METHOD_FN) {
        inject(ast, METHOD_SRC);
    }
    if sync && !present(ast, STEP_FN) {
        inject(ast, STEP_SRC);
    }
}

/// Note a delegation loop (the parser's `__ysv_` / `__ysxv_` for-of)
/// under `s`, and whether it is a sync one. Nested function
/// declarations are their own machines and are visited at the top.
fn scan(s: &Stmt, any: &mut bool, sync: &mut bool) {
    if let Stmt::ForOf {
        var_name,
        forin_obj: None,
        is_await,
        ..
    } = s
        && crate::ast::desugar_generators_forof::is_yieldstar_var(var_name)
    {
        *any = true;
        *sync |= !*is_await;
    }
    for c in crate::ast::desugar_with::walk::stmt_children_ref(s) {
        if !matches!(c, Stmt::FnDecl { .. }) {
            scan(c, any, sync);
        }
    }
}

fn inject(ast: &mut Ast, src: &'static str) {
    let Ok(tokens) = crate::lexer::tokenize(src) else {
        return;
    };
    let expr_base = ast.exprs.len();
    let type_ann_base = ast.type_ann_spans.len();
    let Ok(offset) = crate::parser::parse_into(src, &tokens, ast) else {
        return;
    };
    // injected spans index the helper source, not the user's file
    let sentinel = crate::lexer::Span { start: 0, end: 0 };
    for sp in ast.type_ann_spans.iter_mut().skip(type_ann_base) {
        *sp = sentinel;
    }
    for sp in ast.expr_spans.iter_mut().skip(expr_base) {
        *sp = sentinel;
    }
    for s in &mut ast.stmts[offset..] {
        crate::modules::splice::clear_injected_spans(s);
    }
}
