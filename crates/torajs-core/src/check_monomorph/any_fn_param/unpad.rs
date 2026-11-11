//! The call sites of a body that runs a default its callers would
//! otherwise supply.

use std::collections::HashMap;

use super::{marked_params, moved_defaults, visible_params};
use crate::ast::{Ast, BinOp, Expr, ExprId, Param, Stmt};
use crate::check::{Checker, Type, WidenTarget};
use crate::ssa_lower_generics_monomorph::Generics;

/// A call to an instantiation whose body runs a default the caller
/// would otherwise supply hands that slot `undefined` instead, so the
/// guard evaluates the default once, in the callee.
pub(in crate::check_monomorph) fn unpad_moved_defaults(
    c: &mut Checker,
    ast: &mut Ast,
    generics: &Generics,
    cache: &HashMap<(String, Vec<String>), String>,
    call_retargets: &HashMap<ExprId, String>,
) {
    let by_mono: HashMap<&str, (&str, &[String])> = (cache.iter())
        .map(|((n, k), m)| (m.as_str(), (n.as_str(), k.as_slice())))
        .collect();
    let mut calls: Vec<(ExprId, &str)> = (call_retargets.iter())
        .map(|(e, m)| (*e, m.as_str()))
        .collect();
    calls.sort_by_key(|(e, _)| e.0);
    for (eid, mono) in calls {
        let Some(&(name, key)) = by_mono.get(mono) else {
            continue;
        };
        let Some((_, params, _, _)) = generics.get(name) else {
            continue;
        };
        let visible = visible_params(ast, name, params);
        let marked = marked_params(key, &visible);
        unpad_call(c, ast, eid, (name, params), &visible, &marked);
    }
}

/// [`unpad_moved_defaults`] for the calls the any-widen lane retargets
/// to a clone of a plain function taking some parameters as `any`
/// (`Checker::any_widen_mono_sites`).
pub(in crate::check_monomorph) fn unpad_widened_defaults(
    c: &mut Checker,
    ast: &mut Ast,
    call_retargets: &HashMap<ExprId, String>,
) {
    let clone_of = |e: &ExprId, name: &str| {
        (call_retargets.get(e)).is_some_and(|m| {
            m.strip_prefix(name)
                .is_some_and(|s| s.starts_with("$$anyw"))
        })
    };
    type Site = (ExprId, String, Vec<(usize, WidenTarget)>);
    let mut calls: Vec<Site> = (c.any_widen_mono_sites.iter())
        .filter(|(e, (name, _))| clone_of(e, name))
        .map(|(e, (name, idxs))| (*e, name.clone(), idxs.clone()))
        .collect();
    calls.sort_by_key(|(e, _, _)| e.0);
    for (eid, name, idxs) in calls {
        let Some(params) = ast.stmts.iter().find_map(|s| match s {
            Stmt::FnDecl {
                name: n, params, ..
            } if *n == name => Some(params.clone()),
            _ => None,
        }) else {
            continue;
        };
        let visible = visible_params(ast, &name, &params);
        let marked: Vec<usize> = idxs
            .iter()
            .filter_map(|(i, _)| visible.get(*i).copied())
            .collect();
        unpad_call(c, ast, eid, (&name, &params), &visible, &marked);
        for (i, _) in idxs.iter().filter(|(_, t)| *t == WidenTarget::Scalar) {
            keep_caller_default(c, ast, eid, &name, *i);
        }
    }
}

/// Argument `i` of call `eid`, into a widened parameter of `name` whose
/// default only the caller can run, becomes `v === undefined ?
/// <default> : v` (`check_type_of_call::any_widen::caller_dflt`, which
/// admitted only a `v` read by name, cast or not, and typed the default
/// here); `v` is read at the name's own type. A pad already is the
/// default.
fn keep_caller_default(c: &mut Checker, ast: &mut Ast, eid: ExprId, name: &str, i: usize) {
    use crate::check_type_of_call::any_widen::caller_dflt::{kept_default, read_name};
    let Some(d) = kept_default(ast, name, i) else {
        return;
    };
    let Expr::Call { args, .. } = ast.get_expr(eid) else {
        return;
    };
    let Some(&a) = args.get(i).filter(|&&a| a != d) else {
        return;
    };
    let Some((v, at)) = read_name(ast, a).map(|(v, at)| (v.to_string(), at)) else {
        return;
    };
    let ty = c.expr_types.get(&at).cloned().unwrap_or(Type::Any);
    let read = ast.add_expr(Expr::Ident(v.clone()));
    let pass = ast.add_expr(Expr::Ident(v));
    let undef = ast.add_expr(Expr::Ident("undefined".into()));
    let cond = ast.add_expr(Expr::BinOp {
        op: BinOp::Eq,
        left: read,
        right: undef,
    });
    let pick = ast.add_expr(Expr::Ternary {
        cond,
        then_branch: d,
        else_branch: pass,
    });
    let types = [
        (read, ty.clone()),
        (pass, ty),
        (undef, Type::Undefined),
        (cond, Type::Boolean),
        (pick, Type::Any),
    ];
    c.expr_types.extend(types);
    if let Expr::Call { args, .. } = &mut ast.exprs[eid.0 as usize] {
        args[i] = pick;
    }
}

/// Hand `undefined` to every slot of call `eid` whose default the body
/// of `name`'s instantiation taking the `marked` parameters as `any`
/// runs, where the default pad supplied the argument: past the written
/// count, or standing for a written `undefined`
/// (`Ast::default_undefined_slots`: in a cloned body the slot holds a
/// copy of the default, not its node).
fn unpad_call(
    c: &mut Checker,
    ast: &mut Ast,
    eid: ExprId,
    (name, params): (&str, &[Param]),
    visible: &[usize],
    marked: &[usize],
) {
    if marked.is_empty() {
        return;
    }
    let written = ast.default_padded_argc.get(&eid).copied();
    let subst = ast.default_undefined_slots.get(&eid).cloned();
    for (j, _) in moved_defaults(ast, name, params, marked) {
        let Expr::Call { callee, args } = ast.get_expr(eid) else {
            return;
        };
        // a method called by name leaves its receiver out of the arguments
        let recv = usize::from(matches!(ast.get_expr(*callee), Expr::Member { .. }));
        let Some(i) = (visible.iter().position(|&v| v == j)).and_then(|i| i.checked_sub(recv))
        else {
            continue;
        };
        let Some(&a) = args.get(i) else {
            continue;
        };
        let undef_already = matches!(ast.get_expr(a), Expr::Ident(n) if n == "undefined");
        let padded =
            written.is_some_and(|w| i >= w) || subst.as_ref().is_some_and(|s| s.contains(&i));
        if undef_already || !padded {
            continue;
        }
        let undef = ast.add_expr(Expr::Ident("undefined".into()));
        c.expr_types.insert(undef, Type::Undefined);
        if let Expr::Call { args, .. } = &mut ast.exprs[eid.0 as usize] {
            args[i] = undef;
        }
    }
}
