//! Which top-level functions are wrappers of a built-in module.

use super::super::super::{Ast, Expr, ExprId, Stmt};
use crate::modules::load_builtin::is_reserved_namespace;
use std::collections::HashMap;
use std::ops::Range;

/// The runtime call a wrapper stands for: its namespace and method.
pub(super) type Target = (String, String);

/// How many top-level statements declare each name.
pub(super) fn declared(ast: &Ast) -> HashMap<&String, usize> {
    let mut declared: HashMap<&String, usize> = HashMap::new();
    for s in &ast.stmts {
        if let Stmt::FnDecl { name, .. }
        | Stmt::LetDecl { name, .. }
        | Stmt::ClassDecl { name, .. } = s
        {
            *declared.entry(name).or_default() += 1;
        }
    }
    declared
}

/// Every wrapper, by name, that no other top-level statement declares.
pub(super) fn wrappers(
    ast: &Ast,
    builtin_exprs: &[Range<usize>],
    declared: &HashMap<&String, usize>,
) -> HashMap<String, Target> {
    (ast.stmts.iter())
        .filter_map(|s| wrapper(ast, s, builtin_exprs))
        .filter(|(n, _)| declared.get(n) == Some(&1))
        .collect()
}

/// Whether a built-in module's source parsed into `e`.
pub(super) fn in_builtin(builtin_exprs: &[Range<usize>], e: ExprId) -> bool {
    (builtin_exprs.iter()).any(|r| r.contains(&(e.0 as usize)))
}

fn wrapper(ast: &Ast, s: &Stmt, builtin_exprs: &[Range<usize>]) -> Option<(String, Target)> {
    let Stmt::FnDecl {
        name,
        type_params,
        params,
        body,
        is_generator: false,
        ..
    } = s
    else {
        return None;
    };
    // an async function returns a promise of the call, not the call
    if ast.async_fns.contains(name) || ast.async_generator_fns.contains(name) {
        return None;
    }
    let ([only], true) = (body.as_slice(), type_params.is_empty()) else {
        return None;
    };
    let (Stmt::Return(Some(call)) | Stmt::Expr(call)) = only else {
        return None;
    };
    let Expr::Call { callee, args } = ast.get_expr(*call) else {
        return None;
    };
    let Expr::Member { obj, name: method } = ast.get_expr(*callee) else {
        return None;
    };
    let Expr::Ident(ns) = ast.get_expr(*obj) else {
        return None;
    };
    let forwards = args.len() == params.len()
        && params.iter().zip(args).all(|(p, a)| {
            // an optional parameter binds the argument itself or
            // `undefined`, so forwarding it forwards the argument
            p.default
                .is_none_or(|d| crate::ast::is_absent_default(ast, d))
                && !p.is_rest
                && matches!(ast.get_expr(*a), Expr::Ident(n) if *n == p.name)
        });
    let reserved = is_reserved_namespace(ns) && in_builtin(builtin_exprs, *call);
    (forwards && reserved).then(|| (name.clone(), (ns.clone(), method.clone())))
}
