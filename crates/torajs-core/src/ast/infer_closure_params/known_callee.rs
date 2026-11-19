//! The parameters of an arrow bound to a module `const` that is only
//! ever called, typed by the arguments every call passes.
//!
//! `const twice = (n) => n * 2; twice(21)`: the arrow is lifted to a
//! closure and, with no context typing it, its parameter is `any`, so
//! `n * 2` and every call of it are `any` (`*` answers a BigInt for a
//! BigInt `n`, §6.1.6). When the binding cannot be reassigned and is
//! never read except as the callee of a call, those calls are the
//! closure's only callers: no other value can reach `n`, so a parameter
//! every call passes a value of one scalar type is of that type, the
//! way a known function's parameter is in a whole-program analysis.
//! The call still goes through the binding, so its TDZ check and the
//! closure value are untouched.
//!
//! A position is typed only when every call passes an argument there
//! that the sniff names with no binding in scope (a literal, or an
//! operator over literals), no call spreads, and the parameter has no
//! default and is not stored into by the body or a closure it makes.
//! The binding must be the program's only declaration of its name (an
//! import of it names the same binding), and the arrow must be a plain
//! one: a `function` expression has its own `this` and `arguments`, an
//! async one answers a promise, and a rest or argv face takes its
//! arguments boxed.

use std::collections::{HashMap, HashSet};

use super::super::{Ast, Expr, ExprId, Stmt, infer_expr_ann_with};
use super::SoleBindings;
use crate::ast::type_ann::kw;

/// Seed `param_only` with the call-site types of every arrow a module
/// `const` holds and only ever calls.
pub(super) fn seed_known_callee_params(
    ast: &Ast,
    sole: &SoleBindings<'_>,
    param_only: &mut HashMap<String, Vec<String>>,
) {
    let held = held_arrows(ast, sole);
    if held.is_empty() {
        return;
    }
    let mut callees: HashSet<ExprId> = HashSet::new();
    let mut calls: HashMap<&str, Vec<&[ExprId]>> = HashMap::new();
    let mut made: HashMap<&str, usize> = HashMap::new();
    for e in &ast.exprs {
        match e {
            Expr::Call { callee, args } => {
                callees.insert(*callee);
                if let Expr::Ident(n) = ast.get_expr(*callee)
                    && held.contains_key(n.as_str())
                {
                    calls.entry(n.as_str()).or_default().push(args);
                }
            }
            Expr::Closure { fn_name, .. } => *made.entry(fn_name.as_str()).or_default() += 1,
            _ => {}
        }
    }
    // a read of the binding other than as a callee, or of the lifted
    // name itself, hands the closure to callers this walk cannot see
    let mut escaped: HashSet<&str> = HashSet::new();
    for (i, e) in ast.exprs.iter().enumerate() {
        if let Expr::Ident(n) = e
            && !(held.contains_key(n.as_str()) && callees.contains(&ExprId(i as u32)))
        {
            escaped.insert(n.as_str());
        }
    }
    for (binding, fn_name) in &held {
        let reached = escaped.contains(binding) || escaped.contains(fn_name.as_str());
        if reached || made.get(fn_name.as_str()) != Some(&1) {
            continue;
        }
        let Some(sites) = calls.get(binding) else {
            continue;
        };
        if sites.iter().any(|args| spreads(ast, args)) {
            continue;
        }
        let Some(params) = user_params(ast, fn_name) else {
            continue;
        };
        // only the body and the closures it makes can store into a
        // parameter
        let stored = crate::ssa_lower_closure_captures::collect_assigned_names_scoped(
            ast,
            std::iter::empty(),
            core::slice::from_ref(*fn_name),
        );
        let anns: Vec<String> = (params.iter().enumerate())
            .map(|(i, p)| {
                let open = p.type_ann.is_some() || p.default.is_some() || p.is_rest;
                if open || stored.contains(&p.name) {
                    return String::new();
                }
                agreed_ann(ast, sites, i).unwrap_or_default()
            })
            .collect();
        if anns.iter().any(|a| !a.is_empty()) {
            param_only.entry(fn_name.to_string()).or_insert(anns);
        }
    }
}

/// Module `const` name → the lifted arrow it holds, for every binding
/// the program declares once and holds a plain arrow in.
fn held_arrows<'a>(ast: &'a Ast, sole: &SoleBindings<'_>) -> HashMap<&'a str, &'a String> {
    // the loader resolves an import to the binding it names in the
    // merged program, so an import of the name is that same binding
    let mut imports: HashMap<&str, usize> = HashMap::new();
    for s in &ast.stmts {
        if let Stmt::ImportDecl { named, .. } = s {
            for (orig, alias) in named {
                *imports.entry(alias.as_ref().unwrap_or(orig)).or_default() += 1;
            }
        }
    }
    (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::LetDecl {
                mutable: false,
                name,
                type_ann: None,
                init,
                is_var: false,
            } => match ast.get_expr(*init) {
                Expr::Closure { fn_name, .. } => Some((name.as_str(), fn_name)),
                _ => None,
            },
            _ => None,
        })
        .filter(|(name, fn_name)| {
            sole.count(name) == 1 + imports.get(name).copied().unwrap_or(0)
                && !(ast.fn_proto_fns.contains(*fn_name)
                    || ast.fn_async_value_fns.contains(*fn_name)
                    || ast.async_ssa.fns.contains(*fn_name)
                    || ast.implicit_rest_fns.contains(*fn_name)
                    || ast.closure_argv_fns.contains(*fn_name))
        })
        .collect()
}

/// The parameters of lifted closure `fn_name` past its `__env` head;
/// `None` for a decl with a receiver.
fn user_params<'a>(ast: &'a Ast, fn_name: &str) -> Option<&'a [crate::ast::Param]> {
    ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl { name, params, .. } if name == fn_name => match params.first() {
            Some(p) if p.name == "__env" => {
                let rest = &params[1..];
                (!rest.iter().any(|p| p.name == "__this")).then_some(rest)
            }
            _ => None,
        },
        _ => None,
    })
}

fn spreads(ast: &Ast, args: &[ExprId]) -> bool {
    args.iter()
        .any(|a| matches!(ast.get_expr(*a), Expr::Spread { .. }))
}

/// The scalar type every call passes at position `i`, named with no
/// binding in scope.
fn agreed_ann(ast: &Ast, sites: &[&[ExprId]], i: usize) -> Option<String> {
    let none = HashMap::new();
    let mut agreed: Option<String> = None;
    for args in sites {
        let ann = infer_expr_ann_with(&ast.exprs, *args.get(i)?, &[], &none, &none)?;
        if !matches!(
            ann.as_str(),
            kw::NUMBER | kw::STRING | kw::BOOLEAN | kw::BIGINT
        ) {
            return None;
        }
        match &agreed {
            Some(a) if *a != ann => return None,
            Some(_) => {}
            None => agreed = Some(ann),
        }
    }
    agreed
}
