//! The function declarations whose function object may be called other
//! than through their typed face, and so take an all-`any` twin.
//!
//! The checker records every read of a function-typed name
//! (`FaceSlots::fn_reads`); here each resolves to the top-level
//! declaration it reaches, directly or through immutable `const h = f`
//! bindings. A read that is no callee may make the declaration's
//! function object, and whoever holds that object may call it with any
//! value (§10.2.1.3 binds the argument as it is). These positions only
//! ever call it through the typed face, as for a closure (`loose`):
//! - the callback of a typed array's iteration, which the lowering
//!   calls directly on elements of the declared type (the escaped-alias
//!   case is rewritten to the shell before, `named_cb`);
//! - the fulfilment handler of a `.then` (or a `.finally` callback,
//!   which takes no argument) over a receiver the checker typed
//!   `Promise<T>` with `T` not `any`, whose reaction calls it by its
//!   code address with a value of that type; a handler the checker
//!   recorded in `then_bare` takes an `any` value instead. A rejection
//!   handler takes the reason, which may be any value;
//! - the init of a binding, or the argument of a parameter of a
//!   top-level function, declared with the function's own parameter
//!   types and only ever called.
//!
//! Every other read makes the declaration loose.

use std::collections::{HashMap, HashSet};

use super::boxed_fns::ValueReads;
use super::loose::same_face;
use crate::ast::{Ast, Expr, ExprId, Param, Stmt};
use crate::check::{Checker, Type};

/// The declarations, in arena order of their first loose read, read as
/// a value at a position that may call the function object through
/// another face than the declaration's own.
pub(super) fn loose_decls<'a>(
    c: &Checker,
    ast: &'a Ast,
    value_reads: &mut ValueReads<'a>,
) -> Vec<String> {
    // a callee read never makes its declaration loose
    let mut values: HashSet<ExprId> = c.face_slots.fn_reads.keys().copied().collect();
    for e in &ast.exprs {
        if let Expr::Call { callee, .. } = e {
            values.remove(callee);
        }
    }
    if values.is_empty() {
        return Vec::new();
    }
    let decls: HashMap<&str, &[Param]> = (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::FnDecl { name, params, .. } => Some((name.as_str(), params.as_slice())),
            _ => None,
        })
        .collect();
    let mut reads: Vec<(ExprId, String)> = (c.face_slots.fn_reads.iter())
        .filter(|(e, _)| values.contains(e))
        .filter_map(|(e, n)| resolve(c, ast, &decls, n).map(|d| (*e, d)))
        .collect();
    if reads.is_empty() {
        return Vec::new();
    }
    reads.sort_unstable_by_key(|(e, _)| e.0);
    let mut typed = typed_only_args(c, ast);
    let value_names = value_reads.names(ast);
    typed.extend(called_only_slots(c, ast, value_names, &decls, &reads));
    let mut out: Vec<String> = Vec::new();
    for (eid, decl) in reads {
        if !typed.contains(&eid) && !out.contains(&decl) {
            out.push(decl);
        }
    }
    out
}

/// The declaration a recorded read of `name` reaches: the top-level
/// declaration itself, or the one a top-level `const h = f` holds.
fn resolve(c: &Checker, ast: &Ast, decls: &HashMap<&str, &[Param]>, name: &str) -> Option<String> {
    if decls.contains_key(name) {
        return Some(name.to_string());
    }
    if !c.face_slots.const_fn_names.contains(name) {
        return None;
    }
    let (init, _) = crate::ast_refs::unique_toplevel_binding(ast, name)?;
    let held = c.face_slots.const_fn_inits.get(&init)?;
    Some(held.decl.clone())
}

/// The handler and callback arguments of the typed iteration and
/// fulfilment positions.
fn typed_only_args(c: &Checker, ast: &Ast) -> HashSet<ExprId> {
    let mut out = HashSet::new();
    for e in &ast.exprs {
        let Expr::Call { callee, args } = e else {
            continue;
        };
        let Expr::Member { obj, name } = ast.get_expr(*callee) else {
            continue;
        };
        if c.expr_types.get(callee) == Some(&Type::Any) {
            continue;
        }
        let recv = c.expr_types.get(obj);
        let typed = match name.as_str() {
            "map" | "filter" | "reduce" | "reduceRight" | "forEach" | "find" | "findIndex"
            | "findLast" | "findLastIndex" | "some" | "every" => {
                matches!(recv, Some(Type::Array(el)) if **el != Type::Any)
            }
            "then" | "finally" => matches!(recv, Some(Type::Promise(t)) if **t != Type::Any),
            _ => false,
        };
        if typed
            && let Some(&a) = args.first()
            && !c.face_slots.then_bare.contains_key(&a)
        {
            out.insert(a);
        }
    }
    out
}

/// The reads that initialise a binding, or fill a parameter of a
/// top-level function, declared with the declaration's own parameter
/// types and never read but as a callee. A call whose argument list
/// keeps a dynamic `...spread` hands its arguments through `any`, and
/// a callee name that may resolve to another binding has unknown
/// parameters. `value_names` are the identifiers read other than as a
/// callee.
fn called_only_slots(
    c: &Checker,
    ast: &Ast,
    value_names: &HashSet<&str>,
    decls: &HashMap<&str, &[Param]>,
    reads: &[(ExprId, String)],
) -> HashSet<ExprId> {
    let held: HashMap<ExprId, &str> = reads.iter().map(|(e, d)| (*e, d.as_str())).collect();
    let read_as_value = |n: &str| {
        value_names.contains(n)
            || c.boxed_callees.by_name.contains_key(n)
            || c.boxed_callees.bound.contains(n)
    };
    let mut out = HashSet::new();
    crate::ast::walk_stmts(&ast.stmts, &mut |s| {
        if let Stmt::LetDecl {
            name,
            type_ann,
            init,
            ..
        } = s
            && let Some(decl) = held.get(init)
            && !read_as_value(name)
            && type_ann.as_deref().is_none_or(|a| same_face(c, a, decl))
        {
            out.insert(*init);
        }
    });
    param_slots(c, ast, decls, &held, &read_as_value, &mut out);
    out
}

/// The arguments that fill a parameter of a top-level function declared
/// with the read declaration's own face, for [`called_only_slots`].
fn param_slots(
    c: &Checker,
    ast: &Ast,
    decls: &HashMap<&str, &[Param]>,
    held: &HashMap<ExprId, &str>,
    read_as_value: &impl Fn(&str) -> bool,
    out: &mut HashSet<ExprId>,
) {
    for e in &ast.exprs {
        let Expr::Call { callee, args } = e else {
            continue;
        };
        let Expr::Ident(g) = ast.get_expr(*callee) else {
            continue;
        };
        let Some(params) = decls.get(g.as_str()) else {
            continue;
        };
        if args
            .iter()
            .any(|a| matches!(ast.get_expr(*a), Expr::Spread { .. }))
            || !args.iter().any(|a| held.contains_key(a))
            || super::named_cb::shadowed_at(ast, g, *callee)
        {
            continue;
        }
        for (a, p) in args.iter().zip(params.iter()) {
            if let Some(decl) = held.get(a)
                && !p.is_rest
                && !read_as_value(&p.name)
                && p.type_ann
                    .as_deref()
                    .is_some_and(|ann| same_face(c, ann, decl))
            {
                out.insert(*a);
            }
        }
    }
}
