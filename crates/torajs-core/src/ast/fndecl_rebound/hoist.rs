//! The hoisting guard: whether the slot the rewrite makes can stand
//! where the declaration stood. Moved out of the parent at the
//! file-size limit; the parent keeps which declarations route.

use crate::ast::free_vars::free_vars_of_body;
use crate::ast::{Ast, Expr, Stmt};

/// `name` and every function declared in `list` whose body reaches it,
/// directly or through another such function. A function declaration
/// is callable from the list's first statement on (§16.2.1.6.4,
/// §10.2.11), so an earlier call to one declared after the rewritten
/// slot reads the slot before it is written.
pub(super) fn reaching_names(ast: &Ast, list: &[Stmt], name: &str) -> Vec<String> {
    let mut fns: Vec<(&str, Vec<String>)> = Vec::new();
    collect_fns(ast, list, &mut fns);
    let mut out = vec![name.to_string()];
    let mut grew = true;
    while grew {
        grew = false;
        for (f, reads) in &fns {
            if !out.iter().any(|n| n == f) && reads.iter().any(|r| out.contains(r)) {
                out.push(f.to_string());
                grew = true;
            }
        }
    }
    out
}

fn collect_fns<'a>(ast: &Ast, list: &'a [Stmt], fns: &mut Vec<(&'a str, Vec<String>)>) {
    for s in list {
        match s {
            Stmt::FnDecl { name, .. } => {
                fns.push((name, free_vars_of_body(ast, &[], std::slice::from_ref(s))));
            }
            Stmt::Multi(inner) => collect_fns(ast, inner, fns),
            _ => {}
        }
    }
}

/// The first statement before the declaration that names any of
/// `reaching` (see [`reaching_names`]). The rewrite stays in place, so a
/// program that may read the name earlier keeps the declaration form
/// and today's answer. Deliberately coarse: a preceding declaration's
/// body only *holds* the name for later, but counting it costs one
/// un-routed program and never a wrong one.
pub(super) fn read_before(ast: &Ast, earlier: &[Stmt], reaching: &[String]) -> Option<usize> {
    let reads = |s: &Stmt| free_vars_of_body(ast, &[], std::slice::from_ref(s));
    (earlier.iter()).position(|s| reads(s).iter().any(|n| reaching.contains(n)))
}

/// Whether every statement of `span` that names any of `reaching` is a
/// namespace object's literal: its field over the binding is a cell,
/// read only once the object is reached, so a slot made in front of it
/// serves it.
pub(super) fn only_namespaces_read(ast: &Ast, span: &[Stmt], reaching: &[String]) -> bool {
    span.iter().all(|s| match s {
        Stmt::LetDecl { init, .. } if is_namespace_object(ast, *init) => true,
        Stmt::Multi(inner) => only_namespaces_read(ast, inner, reaching),
        s => read_before(ast, std::slice::from_ref(s), reaching).is_none(),
    })
}

/// The literal the resolver mints for a namespace object: every field
/// is one it recorded in `ns_binding_fields`. A program's own `let`
/// that merely shares the alias's name never qualifies.
fn is_namespace_object(ast: &Ast, init: crate::ast::ExprId) -> bool {
    match ast.get_expr(init) {
        Expr::ObjectLit { fields } => {
            !fields.is_empty()
                && fields
                    .iter()
                    .all(|(_, v)| ast.ns_binding_fields.contains(v))
        }
        _ => false,
    }
}
