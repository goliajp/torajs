//! A program whose every `fetch` is the callee of a direct call gets a
//! typed `fetch`: [`DIRECT`] takes its input as a string, so a call
//! with a string input converts nothing and the function has no `any`
//! parameter. The calls are retargeted to it when it is injected
//! ([`retarget`]), and the checker records each argument the typed
//! function does not take ([`arg_read`]); the hand-over rewrites them
//! ([`rewrite_args`]):
//!
//! - an instance of the injected `URL` reads as its `href`, which is
//!   what WebIDL's `USVString` conversion answers for it;
//! - any other input that is not a string, and any call with an
//!   `init`, goes to a helper that takes `any` and converts as the
//!   value `fetch` does: [`ANY_INPUT`] for an input alone, [`ANY`]
//!   with an `init`. The conversion throws inside the helper, so the
//!   call answers a rejected promise as `fetch` must.
//!
//! The helpers are injected only for a program whose check asked for
//! them: the check records a request on the AST and the driver
//! compiles the program again with it seeded, as it does for a
//! generator's twin. A program whose calls all take a string pays for
//! neither.
//!
//! The function is never a value: a program that reads `fetch` any
//! other way, writes it, reads it through the global object or uses
//! the global object as a value keeps the value `fetch`, which takes
//! `any`.

use std::collections::{HashMap, HashSet};

use super::super::free_vars_write::unbound_sites;
use super::super::{Ast, Expr, ExprId, Stmt, toplevel_binds};
use crate::check::Type;

/// The typed function the direct calls are retargeted to.
pub(crate) const DIRECT: &str = "__fetch";

/// The helper for a call whose input alone is not a string.
pub(crate) const ANY_INPUT: &str = "__fetch_any_input";

/// The helper for a call with an `init`.
pub(crate) const ANY: &str = "__fetch_any";

/// The request that injects [`ANY_INPUT`].
pub(crate) const ANY_INPUT_REQUEST: &str = "fetch:any-input";

/// The request that injects [`ANY`].
pub(crate) const ANY_REQUEST: &str = "fetch:any";

/// Every read of `fetch` the program spells is the callee of a direct
/// call with one or two arguments, none spread, and no other way
/// reaches the function: no write of it, no read through the global
/// object, no use of the global object as a value, and none of the
/// names this module injects spelled by the program. Read off the
/// program as written, before anything is injected.
pub(super) fn direct(ast: &Ast) -> bool {
    let mut reads = 0usize;
    let mut calls = 0usize;
    for e in &ast.exprs {
        match e {
            Expr::Ident(n) if n == super::inject_fetch::NAME => reads += 1,
            Expr::Call { callee, args } if matches!(ast.get_expr(*callee), Expr::Ident(n) if n == super::inject_fetch::NAME) =>
            {
                let spread = |a: &ExprId| matches!(ast.get_expr(*a), Expr::Spread { .. });
                if !(1..=2).contains(&args.len()) || args.iter().any(spread) {
                    return false;
                }
                calls += 1;
            }
            _ => {}
        }
    }
    let spelled = |n: &str| ast.source_dunder_idents.contains(n);
    reads == calls
        && ![DIRECT, ANY_INPUT, ANY].into_iter().any(spelled)
        && !super::inject_fetch::written(ast)
        && !super::reads_through_global_object(ast, super::inject_fetch::NAME)
        && !super::global_value_use(ast)
}

/// Undoes the parse's record of the names this module injects as
/// spelled by the program: [`direct`] admits only a program that spells
/// none of them, and the check tells the injected [`DIRECT`] from a
/// program's own function by that record ([`arg_read`]).
pub(super) fn unrecord(ast: &mut Ast) {
    for n in [DIRECT, ANY_INPUT, ANY] {
        ast.source_dunder_idents.remove(n);
    }
}

/// Retargets every call of `fetch` that no enclosing scope binds a
/// `fetch` for to [`DIRECT`]; false when a lifted closure captures the
/// name, whose calls cannot be told apart here.
pub(super) fn retarget(ast: &mut Ast) -> bool {
    let top: Vec<&Stmt> = ast.stmts.iter().collect();
    let Some(free) = unbound_sites(ast, &top, super::inject_fetch::NAME) else {
        return false;
    };
    for site in free {
        ast.exprs[site.0 as usize] = Expr::Ident(DIRECT.to_string());
    }
    true
}

/// How the hand-over rewrites a call of [`DIRECT`] the checker
/// recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum FetchRead {
    /// The input `u` becomes `u.href`.
    Href,
    /// The call goes to [`ANY_INPUT`].
    AnyInput,
    /// The call goes to [`ANY`].
    Any,
}

/// How a call of `callee` with `argc` arguments, whose input has type
/// `ty`, is read; `None` for a call [`DIRECT`] takes as it is, or one
/// of another function.
pub(crate) fn arg_read(ast: &Ast, callee: &str, argc: usize, ty: &Type) -> Option<FetchRead> {
    if callee != DIRECT || ast.source_dunder_idents.contains(DIRECT) {
        return None;
    }
    if argc > 1 {
        return Some(FetchRead::Any);
    }
    match ty {
        Type::String => None,
        // an instance of the injected `URL`, whose string is its href
        t if super::url::printed(ast, t) => Some(FetchRead::Href),
        _ => Some(FetchRead::AnyInput),
    }
}

/// Rewrites each recorded call in `ast`, typing the expressions it
/// makes in `types`. A call whose helper the program does not have yet
/// asks for it on `ast` instead: the driver compiles again.
pub(crate) fn rewrite_args(
    ast: &mut Ast,
    reads: HashSet<(ExprId, FetchRead)>,
    types: &mut HashMap<ExprId, Type>,
) {
    if reads.is_empty() {
        return;
    }
    let mut reads: Vec<_> = reads.into_iter().collect();
    reads.sort();
    for (call, read) in reads {
        let Expr::Call { callee, args } = ast.get_expr(call).clone() else {
            continue;
        };
        let (helper, request) = match read {
            FetchRead::Href => {
                let name = "href".to_string();
                let href = ast.add_expr(Expr::Member { obj: args[0], name });
                types.insert(href, Type::String);
                if let Expr::Call { args, .. } = &mut ast.exprs[call.0 as usize] {
                    args[0] = href;
                }
                continue;
            }
            FetchRead::AnyInput => (ANY_INPUT, ANY_INPUT_REQUEST),
            FetchRead::Any => (ANY, ANY_REQUEST),
        };
        if !toplevel_binds(ast, helper) {
            ast.generator_twin_requests.insert(request.to_string());
            continue;
        }
        let ret = match types.get(&callee) {
            Some(Type::Function(_, ret)) => (**ret).clone(),
            _ => types.get(&call).cloned().unwrap_or(Type::Any),
        };
        let args: Vec<ExprId> = (args.iter())
            .map(|&a| {
                let ty_ann = "any".to_string();
                let a = ast.add_expr(Expr::As { expr: a, ty_ann });
                types.insert(a, Type::Any);
                a
            })
            .collect();
        let callee = ast.add_expr(Expr::Ident(helper.to_string()));
        let fn_ty = Type::Function(vec![Type::Any; args.len()], Box::new(ret));
        types.insert(callee, fn_ty);
        ast.exprs[call.0 as usize] = Expr::Call { callee, args };
    }
}
