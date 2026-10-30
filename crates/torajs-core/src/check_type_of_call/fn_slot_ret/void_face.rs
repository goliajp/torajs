//! The type of a call through a `=> void` slot.
//!
//! TS lets a function that returns a value stand where `=> void` is
//! expected, and a call through the slot answers that value
//! (`const h: () => void = () => 7; h()` is 7). So the call reads
//! `undefined` only when every function the slot can hold returns
//! nothing, or when nothing reads the answer (a call in statement
//! position). Otherwise it types `any` and rides the boxed entry, which
//! hands the value back; a store out of sight leaves the call `any`.
//!
//! The boxed entry takes at most `MAX_BOXED_PARAMS` arguments, and a
//! function with more has none: a call that could reach one keeps the
//! native entry and reads `undefined`.

use super::{assign_stores, param_stores};
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check::{Checker, FnSlot, Type};
use crate::ssa_lower_boxed_entry::MAX_BOXED_PARAMS;

/// The slot a call reads through, before its stores are collected.
enum Slot<'a> {
    Let(&'a str, ExprId),
    Param(&'a str, String),
}

/// The type of call `eid` through `callee`, whose type declares return
/// `void`.
pub(super) fn ret_face(checker: &mut Checker, ast: &Ast, eid: ExprId, callee: ExprId) -> Type {
    // only a binding or parameter slot is in the census
    if checker.widen_ret_declared || !matches!(ast.get_expr(callee), Expr::Ident(_)) {
        return Type::Undefined;
    }
    if checker.fn_slot_ret.stmt_call == Some(eid) {
        checker.fn_slot_ret.discarded.insert(eid);
        return Type::Undefined;
    }
    if checker.fn_slot_ret.discarded.contains(&eid) || !holds_value(checker, ast, callee) {
        return Type::Undefined;
    }
    // TS still types the call `void`: a position that takes no `void`
    // rejects it in the declared run (`check_entry::check_to_fixpoint`)
    checker.widen_ret_any.insert(eid);
    checker.fn_slot_ret.any.insert(eid);
    Type::Any
}

/// May the `=> void` slot `callee` reads hold a function that returns a
/// value, which a call reaching the boxed entry hands back?
pub(super) fn holds_value(checker: &mut Checker, ast: &Ast, callee: ExprId) -> bool {
    let wide = matches!(checker.expr_types.get(&callee), Some(Type::Function(ps, _))
        if ps.len() > MAX_BOXED_PARAMS);
    if wide {
        return false;
    }
    let Some((key, slot)) = slot(checker, ast, callee) else {
        return false;
    };
    let kept = match checker.fn_slot_ret.kept.get(&key) {
        Some(k) => *k,
        None => {
            let stores = match slot {
                Slot::Let(n, init) => let_stores(ast, n, init),
                Slot::Param(n, owner) if settles_executor(ast, &owner, n) => {
                    Some(assign_stores(ast, n).collect())
                }
                Slot::Param(n, owner) => {
                    param_stores(ast, &owner, n).map(|s| s.into_iter().map(|(_, e)| e).collect())
                }
            };
            let k = stores.is_some_and(|stores| {
                stores.iter().all(|e| returns_nothing(checker, ast, *e))
                    || stores.iter().any(|e| wide_store(ast, *e))
            });
            checker.fn_slot_ret.kept.insert(key, k);
            k
        }
    };
    !kept
}

/// Is `n` one of the first two parameters of the closure literal
/// `owner` handed straight to `new Promise`? The constructor calls it
/// with the promise's resolving functions (§27.2.3.1 step 9), and each
/// of them returns `undefined` on every path (§27.2.1.3.1, §27.2.1.3.2);
/// only an assignment to the name stores anything else. A
/// literal that names itself is called by that name too, so it is not
/// such a closure.
fn settles_executor(ast: &Ast, owner: &str, n: &str) -> bool {
    use crate::ast_desugar_builtin_new::promise::context::executor_helper;
    let params = ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl { name, params, .. } if name == owner => Some(params),
        _ => None,
    });
    let Some(params) = params else {
        return false;
    };
    let at = (params.iter())
        .filter(|p| !p.name.starts_with("__"))
        .position(|p| p.name == n);
    if !at.is_some_and(|i| i < 2) {
        return false;
    }
    let mut site = None;
    for (i, e) in ast.exprs.iter().enumerate() {
        match e {
            Expr::Closure { fn_name, .. } if fn_name == owner => site = Some(ExprId(i as u32)),
            Expr::Ident(g) if g == owner => return false,
            _ => {}
        }
    }
    let Some(site) = site else {
        return false;
    };
    ast.exprs.iter().any(|e| {
        matches!(e, Expr::Call { callee, args }
            if args.first() == Some(&site)
                && matches!(ast.get_expr(*callee), Expr::Ident(h) if executor_helper(h).is_some()))
    })
}

/// The binding, parameter or census slot `callee` reads, keyed apart
/// from the census of other returns.
fn slot<'a>(checker: &mut Checker, ast: &'a Ast, callee: ExprId) -> Option<(String, Slot<'a>)> {
    match ast.get_expr(callee) {
        Expr::Ident(n) => {
            let decl = match checker.lookup(n) {
                Some(info) => info.fn_slot.or(info.decl),
                // a named body reaches a top-level binding as a global
                None => top_level_let(ast, n),
            };
            match decl? {
                FnSlot::Let(init) => Some((format!("void:let:{}", init.0), Slot::Let(n, init))),
                FnSlot::Param(owner) => {
                    Some((format!("void:param:{owner}:{n}"), Slot::Param(n, owner)))
                }
            }
        }
        // a property or return slot keeps the native entry for now
        _ => None,
    }
}

fn top_level_let(ast: &Ast, n: &str) -> Option<FnSlot> {
    ast.stmts.iter().find_map(|s| match s {
        Stmt::LetDecl { name, init, .. } if name == n => Some(FnSlot::Let(*init)),
        _ => None,
    })
}

/// Every value stored into the binding `n` declared with initializer
/// `init`: the initializer, and for a mutable binding every assignment
/// to the name.
fn let_stores(ast: &Ast, n: &str, init: ExprId) -> Option<Vec<ExprId>> {
    let mutable = find_let(&ast.stmts, init)?;
    let mut out = vec![init];
    if mutable {
        out.extend(assign_stores(ast, n));
    }
    Some(out)
}

/// Whether the declaration with initializer `at` is mutable.
fn find_let(stmts: &[Stmt], at: ExprId) -> Option<bool> {
    let mut found = None;
    for s in stmts {
        if let Stmt::LetDecl { init, mutable, .. } = s
            && *init == at
        {
            return Some(*mutable);
        }
        crate::ast::stmt_nested_lists::for_each_nested_list(s, &mut |inner| {
            if found.is_none() {
                found = find_let(inner, at);
            }
        });
        if found.is_some() {
            return found;
        }
    }
    found
}

/// The function `store` names, if it is a closure or a declaration.
fn fn_named(ast: &Ast, store: ExprId) -> Option<&str> {
    match ast.get_expr(store) {
        Expr::Closure { fn_name, .. } => Some(fn_name),
        Expr::Ident(g) => Some(g),
        _ => None,
    }
}

/// Does the function `store` holds return nothing?
fn returns_nothing(checker: &Checker, ast: &Ast, store: ExprId) -> bool {
    let Some(name) = fn_named(ast, store) else {
        return false;
    };
    if ast.async_fns.contains(name) || ast.async_generator_fns.contains(name) {
        return false;
    }
    matches!(checker.globals.get(name), Some(Type::Function(_, r))
        if matches!(**r, Type::Void | Type::Undefined | Type::Never))
}

/// Is `store` a function with more parameters than the boxed entry
/// takes?
fn wide_store(ast: &Ast, store: ExprId) -> bool {
    let Some(name) = fn_named(ast, store) else {
        return false;
    };
    ast.stmts.iter().any(|s| match s {
        Stmt::FnDecl {
            name: g, params, ..
        } if g == name => {
            params.iter().filter(|p| !p.name.starts_with("__")).count() > MAX_BOXED_PARAMS
        }
        _ => false,
    })
}
