//! A direct call of a built-in module's export lowers to the runtime
//! helper itself.
//!
//! A built-in module loads as a synthesized module whose every export
//! is a function forwarding its parameters to the runtime namespace
//! (`modules::load_builtin`). Calling one of them by its imported
//! binding is the same call as calling the namespace method, so the
//! call site is rewritten to `<namespace>.<export>(…)`, the form the
//! checker and the lowering know directly. A use as a value keeps the
//! function; a wrapper nothing uses as a value any more is dropped.
//!
//! A wrapper is recognized by its shape rather than by a table: a
//! top-level function whose whole body passes its parameters, in
//! order, to a method of a reserved runtime namespace. Any such
//! function means exactly that call, whoever wrote it.

use super::super::namedfn_rebound_scope::{
    block_scoped_expr_ids, captured_expr_ids, rebound_beyond_blocks,
};
use super::super::{Ast, Expr, ExprId, Stmt};
use crate::modules::load_builtin::{RESERVED_FS, RESERVED_FS_PROMISES};
use std::collections::HashSet;

/// One wrapper: the name it landed under, the namespace its body reads
/// and the method it calls.
struct Wrapper {
    name: String,
    ns: String,
    method: String,
}

pub fn lower_builtin_wrapper_calls(ast: &mut Ast) {
    let wrappers: Vec<Wrapper> = ast.stmts.iter().filter_map(|s| wrapper(ast, s)).collect();
    if wrappers.is_empty() {
        return;
    }
    for w in &wrappers {
        lower_calls(ast, w);
    }
    // the module object an unrequested default export evaluates to
    // binds a name nothing reads; dropped, it no longer keeps every
    // wrapper alive
    let read = reads(ast);
    let unread_object = |ast: &Ast, s: &Stmt| match s {
        Stmt::LetDecl {
            name,
            init,
            is_var: false,
            ..
        } if !read.contains(name) => module_object(ast, *init, &wrappers),
        _ => false,
    };
    let gone: Vec<bool> = ast.stmts.iter().map(|s| unread_object(ast, s)).collect();
    drop_stmts(ast, &gone);
    let read = reads(ast);
    let gone: Vec<bool> = (ast.stmts.iter())
        .map(|s| match s {
            Stmt::FnDecl { name, .. } => {
                !read.contains(name) && wrappers.iter().any(|w| w.name == *name)
            }
            _ => false,
        })
        .collect();
    drop_stmts(ast, &gone);
}

/// Take out the statements `gone` marks, tombstoning their expressions
/// as the resolver's dead-copy sweep does for every module statement it
/// drops: no later whole-arena pass may read them back.
fn drop_stmts(ast: &mut Ast, gone: &[bool]) {
    let mut dead: Vec<ExprId> = Vec::new();
    for (s, _) in ast.stmts.iter().zip(gone).filter(|(_, g)| **g) {
        match s {
            Stmt::LetDecl { init, .. } => dead.push(*init),
            Stmt::FnDecl { body, .. } => {
                for b in body {
                    if let Stmt::Return(Some(e)) | Stmt::Expr(e) = b {
                        dead.push(*e);
                    }
                }
            }
            _ => {}
        }
    }
    let mut gone = gone.iter();
    ast.stmts.retain(|_| !gone.next().copied().unwrap_or(false));
    // the shapes a wrapper and the module object are built of
    while let Some(e) = dead.pop() {
        match ast.get_expr(e) {
            Expr::Call { callee, args } => {
                dead.push(*callee);
                dead.extend(args);
            }
            Expr::Member { obj, .. } => dead.push(*obj),
            Expr::ObjectLit { fields } => dead.extend(fields.iter().map(|(_, v)| *v)),
            _ => {}
        }
        ast.tombstone_expr(e);
    }
}

/// The names the program's statements read; the arena also holds the
/// expressions of module copies no statement reaches.
fn reads(ast: &Ast) -> HashSet<String> {
    (ast.stmts.iter())
        .flat_map(|s| crate::ast::free_idents_of_stmt(ast, s))
        .collect()
}

/// Whether `e` is an object literal whose every field is a wrapper.
fn module_object(ast: &Ast, e: ExprId, wrappers: &[Wrapper]) -> bool {
    let Expr::ObjectLit { fields } = ast.get_expr(e) else {
        return false;
    };
    fields.iter().all(|(_, v)| {
        matches!(ast.get_expr(*v), Expr::Ident(n) if wrappers.iter().any(|w| w.name == *n))
    })
}

/// Rewrite every call whose callee reads the wrapper's binding. A name
/// some other scope rebinds where its reads cannot be told apart site
/// by site keeps calling the wrapper.
fn lower_calls(ast: &mut Ast, w: &Wrapper) {
    if rebound_beyond_blocks(&ast.stmts, &w.name) {
        return;
    }
    let mut owned = block_scoped_expr_ids(ast, &w.name);
    owned.extend(captured_expr_ids(ast, &w.name));
    let callees: Vec<ExprId> = (ast.exprs.iter())
        .filter_map(|e| match e {
            Expr::Call { callee, .. } => Some(*callee),
            _ => None,
        })
        .filter(|c| !owned.contains(c))
        .filter(|c| matches!(ast.get_expr(*c), Expr::Ident(n) if *n == w.name))
        .collect();
    for callee in callees {
        let obj = ast.add_expr(Expr::Ident(w.ns.clone()));
        ast.exprs[callee.0 as usize] = Expr::Member {
            obj,
            name: w.method.clone(),
        };
    }
}

fn wrapper(ast: &Ast, s: &Stmt) -> Option<Wrapper> {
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
            p.default.is_none()
                && !p.is_rest
                && matches!(ast.get_expr(*a), Expr::Ident(n) if *n == p.name)
        });
    (forwards && (ns == RESERVED_FS || ns == RESERVED_FS_PROMISES)).then(|| Wrapper {
        name: name.clone(),
        ns: ns.clone(),
        method: method.clone(),
    })
}
