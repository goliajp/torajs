//! Where a name read at one point of a function is declared.

use crate::ast::desugar_async_sm_walk::{visit_expr_children, visit_stmt_exprs};
use crate::ast::stmt_nested_lists::for_each_nested_list;
use crate::ast::{Ast, Expr, ExprId, Param, Stmt};

/// The binding a name read at one point of a function resolves to.
pub(super) enum Binding<'a> {
    /// `let` / `const` / `var` declarations (a repeated `var` gives several)
    Decls(Vec<&'a Stmt>),
    /// a parameter, by its annotation
    Param(Option<&'a str>),
    /// a `catch` parameter
    Catch,
    /// a `for (… of …)` variable, by its annotation
    ForOf(Option<&'a str>),
    /// a declaration this lookup does not classify (a function, a
    /// class, a split-iteration variable)
    Other,
    /// nothing in the function binds the name
    Free,
}

/// Resolve `n` read at `at` in the function `params` / `body`: the
/// innermost enclosing block that binds it, else a `var` of the
/// function, else a parameter. A `var` without an initializer
/// redeclares a parameter and keeps its value. `Free` means no binding
/// of the function is in scope at `at`; a sibling block's binding of
/// the same name is not.
pub(super) fn resolve<'a>(
    ast: &Ast,
    params: &'a [Param],
    body: &'a [Stmt],
    at: ExprId,
    n: &str,
) -> Binding<'a> {
    if let Some(b) = block_binding(ast, body, at, n) {
        return b;
    }
    let vars = var_decls(body, n);
    if let Some(p) = params.iter().find(|p| p.name == n) {
        let redeclares = |s: &&Stmt| match s {
            Stmt::LetDecl { init, .. } => matches!(ast.get_expr(*init), Expr::Uninit),
            _ => false,
        };
        if vars.iter().all(redeclares) {
            return Binding::Param(p.type_ann.as_deref());
        }
    }
    if vars.is_empty() {
        Binding::Free
    } else {
        Binding::Decls(vars)
    }
}

/// Is `n` bound by `params` or by any declaration of `body`, outside
/// nested functions?
pub(super) fn binds_somewhere(params: &[Param], body: &[Stmt], n: &str) -> bool {
    params.iter().any(|p| p.name == n) || binds_anywhere(body, n)
}

/// The binding of `n` in the innermost block of `list` that both
/// encloses `at` and binds `n`, a loop head or `catch` parameter
/// scoping over the part holding `at` included.
fn block_binding<'a>(ast: &Ast, list: &'a [Stmt], at: ExprId, n: &str) -> Option<Binding<'a>> {
    let (mut here, mut other) = (Vec::new(), false);
    let mut entered = false;
    for s in list {
        other |= lexical(s, n, &mut here);
        if entered || matches!(s, Stmt::FnDecl { .. }) || !stmt_contains(ast, s, at) {
            continue;
        }
        entered = true;
        let mut inner = None;
        for_each_nested_list(s, &mut |l| {
            if inner.is_none() && l.iter().any(|t| stmt_contains(ast, t, at)) {
                inner = block_binding(ast, l, at, n);
            }
        });
        if inner.is_some() {
            return inner;
        }
        if let Some(b) = head_binding(ast, s, at, n) {
            return Some(b);
        }
    }
    if !here.is_empty() {
        Some(Binding::Decls(here))
    } else {
        other.then_some(Binding::Other)
    }
}

/// The binding of `n` a compound statement holding `at` introduces
/// for its own parts: a `for (let …)` head, a `for (… of …)` variable
/// over the loop body, a `catch` parameter over the catch body.
fn head_binding<'a>(ast: &Ast, s: &'a Stmt, at: ExprId, n: &str) -> Option<Binding<'a>> {
    let within = |b: &Stmt| stmt_contains(ast, b, at);
    match s {
        Stmt::For { init: Some(i), .. } => {
            let mut head = Vec::new();
            let other = lexical(i, n, &mut head);
            if !head.is_empty() {
                Some(Binding::Decls(head))
            } else {
                other.then_some(Binding::Other)
            }
        }
        Stmt::ForOf {
            var_name,
            var_type_ann,
            body,
            ..
        } if var_name == n && within(body) => Some(Binding::ForOf(var_type_ann.as_deref())),
        Stmt::ForOfSplitIter { var_name, body, .. } if var_name == n && within(body) => {
            Some(Binding::Other)
        }
        Stmt::Try {
            catch_param: Some(p),
            catch_body,
            ..
        } if p == n && catch_body.iter().any(within) => Some(Binding::Catch),
        _ => None,
    }
}

/// Collect the `let` / `const` declarations of `n` that `s` makes in
/// its own block (a `Multi` groups those of one statement, an `export`
/// wraps one); answer whether `s` binds `n` some other way there.
fn lexical<'a>(s: &'a Stmt, n: &str, out: &mut Vec<&'a Stmt>) -> bool {
    let s = unexported(s);
    let group = match s {
        Stmt::Multi(g) => g.as_slice(),
        _ => std::slice::from_ref(s),
    };
    let mut other = false;
    for d in group {
        match d {
            Stmt::LetDecl {
                name,
                is_var: false,
                ..
            } if name == n => out.push(d),
            Stmt::FnDecl { name, .. } | Stmt::ClassDecl { name, .. } => other |= name == n,
            _ => {}
        }
    }
    other
}

fn unexported(s: &Stmt) -> &Stmt {
    match s {
        Stmt::ExportDecl { inner: Some(i), .. } => i,
        _ => s,
    }
}

fn binds_anywhere(body: &[Stmt], n: &str) -> bool {
    body.iter().any(|s| {
        let s = unexported(s);
        let here = match s {
            Stmt::FnDecl { name, .. } | Stmt::ClassDecl { name, .. } => return name == n,
            Stmt::LetDecl { name, .. } | Stmt::UsingDecl { name, .. } => name == n,
            Stmt::ForOf { var_name, .. } | Stmt::ForOfSplitIter { var_name, .. } => var_name == n,
            Stmt::Try { catch_param, .. } => catch_param.as_deref() == Some(n),
            _ => false,
        };
        let mut nested = false;
        for_each_nested_list(s, &mut |l| nested = nested || binds_anywhere(l, n));
        here || nested
    })
}

pub(super) fn each_expr(ast: &Ast, eid: ExprId, f: &mut dyn FnMut(ExprId)) {
    f(eid);
    visit_expr_children(ast, eid, &mut |c| each_expr(ast, c, f));
}

fn stmt_contains(ast: &Ast, s: &Stmt, at: ExprId) -> bool {
    let mut found = false;
    visit_stmt_exprs(s, &mut |e| {
        if !found {
            each_expr(ast, e, &mut |x| found |= x == at);
        }
    });
    found
}

/// The `var` declarations of `n` anywhere in `body`.
fn var_decls<'a>(body: &'a [Stmt], n: &str) -> Vec<&'a Stmt> {
    let mut out = Vec::new();
    for_each_let(body, &mut |s| {
        if matches!(s, Stmt::LetDecl { name, is_var: true, .. } if name == n) {
            out.push(s);
        }
    });
    out
}

/// Every statement of `body`, nested blocks and `export`ed
/// declarations included, outside nested functions.
fn for_each_let<'a>(body: &'a [Stmt], f: &mut dyn FnMut(&'a Stmt)) {
    for s in body {
        let s = unexported(s);
        if matches!(s, Stmt::FnDecl { .. }) {
            continue;
        }
        f(s);
        for_each_nested_list(s, &mut |inner| for_each_let(inner, f));
    }
}
