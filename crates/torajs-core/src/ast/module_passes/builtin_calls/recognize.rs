//! Which top-level functions are wrappers of a built-in module and which
//! objects hold them.

use super::super::super::{Ast, Expr, ExprId, Stmt};
use crate::modules::load_builtin::{RESERVED_FS, RESERVED_FS_PROMISES};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// The runtime call a wrapper stands for: its namespace and method.
pub(super) type Target = (String, String);

/// A top-level `const` bound to an object literal whose fields read
/// wrappers.
pub(super) struct Object {
    /// Field name → the wrapper it holds.
    pub(super) fields: HashMap<String, String>,
    /// Field name → the built-in module's own object it holds
    /// (`fs.promises`, `fs.constants`).
    pub(super) nested: HashMap<String, String>,
    /// Every field the literal itself defines, a wrapper or not.
    pub(super) own: HashSet<String>,
    /// Whether nothing but a member call or read can reach the object,
    /// so a field still holds its wrapper whenever it is called.
    pub(super) sealed: bool,
    /// Whether evaluating the literal does nothing but read wrappers
    /// and other such objects, so dropping it unread changes nothing.
    pub(super) pure: bool,
}

/// Every wrapper, by name, that no other top-level statement declares.
pub(super) fn wrappers(ast: &Ast, builtin_exprs: &[Range<usize>]) -> HashMap<String, Target> {
    let mut declared: HashMap<&String, usize> = HashMap::new();
    for s in &ast.stmts {
        if let Stmt::FnDecl { name, .. }
        | Stmt::LetDecl { name, .. }
        | Stmt::ClassDecl { name, .. } = s
        {
            *declared.entry(name).or_default() += 1;
        }
    }
    (ast.stmts.iter())
        .filter_map(|s| wrapper(ast, s, builtin_exprs))
        .filter(|(n, _)| declared.get(n) == Some(&1))
        .collect()
}

/// Every namespace object, and every top-level `const` bound to an
/// object literal a built-in module evaluated, with a field holding a
/// wrapper.
pub(super) fn objects(
    ast: &Ast,
    wrappers: &HashMap<String, Target>,
    builtin_exprs: &[Range<usize>],
) -> HashMap<String, Object> {
    let consts = consts(ast);
    let module_objects = module_objects(ast, builtin_exprs);
    let mut out = HashMap::new();
    for s in &ast.stmts {
        let Stmt::LetDecl {
            name,
            init,
            mutable: false,
            is_var: false,
            ..
        } = s
        else {
            continue;
        };
        let Expr::ObjectLit { fields } = ast.get_expr(*init) else {
            continue;
        };
        let exotic = ast.namespace_bindings.contains_key(name);
        if !exotic && !in_builtin(builtin_exprs, *init) {
            continue;
        }
        let (mut held, mut nested) = (HashMap::new(), HashMap::new());
        let (mut own, mut plain, mut pure) = (HashSet::new(), true, true);
        for (key, v) in fields {
            let value = match ast.get_expr(*v) {
                Expr::Ident(n) => Some(n),
                _ => None,
            };
            pure &= value.is_some_and(|n| wrappers.contains_key(n) || consts.contains(n));
            // a parser-synthesized key (`__spread__`, `__getter_x`, …)
            // is not a data property of that name
            let key = key.as_str().filter(|k| exotic || !k.starts_with("__"));
            plain &= key.is_some()
                && value.is_some_and(|n| wrappers.contains_key(n) || module_objects.contains(n));
            own.extend(key.map(str::to_string));
            if let (Some(k), Some(n)) = (key, value) {
                if wrappers.contains_key(n) {
                    held.insert(k.to_string(), n.clone());
                } else if module_objects.contains(n) {
                    nested.insert(k.to_string(), n.clone());
                }
            }
        }
        if !held.is_empty() {
            let obj = Object {
                fields: held,
                nested,
                own,
                sealed: plain,
                pure,
            };
            out.insert(name.clone(), obj);
        }
    }
    out
}

/// Every top-level `const` name.
fn consts(ast: &Ast) -> HashSet<&String> {
    (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::LetDecl {
                name,
                mutable: false,
                is_var: false,
                ..
            } => Some(name),
            _ => None,
        })
        .collect()
}

/// The objects a built-in module's own source built, which one of them
/// may hold as a field (`fs.promises`), and every `const` bound to one
/// of them after its declaration: a second default import of a module
/// binds its object this way, whichever importer the module loaded for
/// first.
fn module_objects<'a>(ast: &'a Ast, builtin_exprs: &[Range<usize>]) -> HashSet<&'a String> {
    let mut out = HashSet::new();
    for s in &ast.stmts {
        let Stmt::LetDecl {
            name,
            init,
            mutable: false,
            is_var: false,
            ..
        } = s
        else {
            continue;
        };
        let held = match ast.get_expr(*init) {
            Expr::ObjectLit { .. } => in_builtin(builtin_exprs, *init),
            Expr::Ident(n) => out.contains(n),
            _ => false,
        };
        if held {
            out.insert(name);
        }
    }
    out
}

/// The `const`s [`module_objects`] holds that only alias another of
/// them: reading an object already initialized, evaluating one does
/// nothing, so one nothing reads can go.
pub(super) fn aliases(ast: &Ast, builtin_exprs: &[Range<usize>]) -> HashSet<String> {
    let held = module_objects(ast, builtin_exprs);
    (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::LetDecl { name, init, .. }
                if held.contains(name) && matches!(ast.get_expr(*init), Expr::Ident(_)) =>
            {
                Some(name.clone())
            }
            _ => None,
        })
        .collect()
}

/// Whether a built-in module's source parsed into `e`.
fn in_builtin(builtin_exprs: &[Range<usize>], e: ExprId) -> bool {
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
    let reserved =
        (ns == RESERVED_FS || ns == RESERVED_FS_PROMISES) && in_builtin(builtin_exprs, *call);
    (forwards && reserved).then(|| (name.clone(), (ns.clone(), method.clone())))
}
