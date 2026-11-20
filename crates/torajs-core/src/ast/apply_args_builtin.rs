//! A namespace builtin called with fewer arguments than it reads gets
//! the missing ones as `undefined` at the call site.
//!
//! ECMA-262 chapter 18 (ECMAScript Standard Built-in Objects): an
//! argument the caller did not pass reads as undefined. The checker
//! already admits `Object.freeze()`, but the typed lanes that serve
//! these statics take their operands off the argument list and leave
//! when one is missing. Padding here, next to `apply_default_args`,
//! keeps each call in its own typed lane: the padded call is the call
//! with an explicit `undefined`, which those lanes already answer.
//!
//! The pad records the written count in `default_padded_argc`, so a
//! call that ends up on the any lane (a program that patched the
//! static) drops the pads again and `arguments.length` stays what the
//! source wrote (§10.4.4).
//!
//! The lanes recognize the namespace by its spelling, and so does this
//! pass. It stands down for a name whenever that spelling might not be
//! the builtin: the program binds the name anywhere, assigns to it,
//! assigns it as a property of `this`, deletes it; and for every name
//! when the global object escapes (any use of `globalThis` other than
//! reading one of its other properties), when `eval` is spelled, or
//! when the program binds `undefined` (the pad is that spelling too).

use std::collections::HashSet;

use super::{Ast, Expr, ExprId, Stmt};

const NAMESPACES: [&str; 4] = ["Object", "Reflect", "JSON", "Array"];

/// The receiver `rewrite_toplevel_this` binds a script's top-level
/// `this` to, and the parameter a function's `this` becomes.
const TOPLEVEL_THIS: &str = "__module_this";
const FN_THIS: &str = "__this";

/// How many leading arguments the builtin reads as undefined when they
/// are absent. Not the function's `length`: an optional trailing
/// operand whose absence differs from an explicit undefined stays
/// unpadded — `Reflect.get` / `Reflect.set` default the receiver to the
/// target (§28.1.6, §28.1.13), and `Reflect.construct` defaults
/// newTarget to the target (§28.1.2), where an explicit undefined
/// would fail IsConstructor.
fn required_args(ns: &str, method: &str) -> Option<usize> {
    let n = match (ns, method) {
        (
            "Object",
            "getPrototypeOf"
            | "isFrozen"
            | "isSealed"
            | "isExtensible"
            | "freeze"
            | "seal"
            | "preventExtensions"
            | "getOwnPropertySymbols"
            | "fromEntries"
            | "create"
            | "getOwnPropertyNames"
            | "getOwnPropertyDescriptors"
            | "assign",
        ) => 1,
        ("Object", "getOwnPropertyDescriptor" | "defineProperties") => 2,
        ("Object", "defineProperty") => 3,
        ("Reflect", "isExtensible" | "ownKeys" | "getPrototypeOf") => 1,
        (
            "Reflect",
            "setPrototypeOf" | "get" | "deleteProperty" | "getOwnPropertyDescriptor" | "construct",
        ) => 2,
        ("Reflect", "defineProperty" | "set" | "apply") => 3,
        ("JSON", "stringify") | ("Array", "from") => 1,
        _ => return None,
    };
    Some(n)
}

/// A call site this pass would pad: the call, its namespace, and how
/// many arguments the builtin reads.
struct Site {
    call: usize,
    ns: &'static str,
    want: usize,
}

fn short_sites(ast: &Ast) -> Vec<Site> {
    let mut out = Vec::new();
    for (i, e) in ast.exprs.iter().enumerate() {
        let Expr::Call { callee, args } = e else {
            continue;
        };
        let Expr::Member { obj, name } = ast.get_expr(*callee) else {
            continue;
        };
        let Expr::Ident(ns) = ast.get_expr(*obj) else {
            continue;
        };
        let Some(&ns) = NAMESPACES.iter().find(|n| **n == ns.as_str()) else {
            continue;
        };
        let Some(want) = required_args(ns, name) else {
            continue;
        };
        // a spread's runtime count is unknown; the lane reads it as is
        if args.len() >= want
            || (args.iter()).any(|a| matches!(ast.get_expr(*a), Expr::Spread { .. }))
        {
            continue;
        }
        out.push(Site { call: i, ns, want });
    }
    out
}

pub fn apply_builtin_short_args(ast: &mut Ast) {
    let sites = short_sites(ast);
    if sites.is_empty() {
        return;
    }
    let live = live_namespaces(ast);
    for Site { call, ns, want } in sites {
        if !live.contains(&ns) {
            continue;
        }
        let Expr::Call { callee, args } = &ast.exprs[call] else {
            unreachable!()
        };
        let (callee, mut args) = (*callee, args.clone());
        let written = args.len();
        while args.len() < want {
            // a fresh node per hole, as `apply_default_args` mints them
            args.push(ast.add_expr(Expr::Ident("undefined".into())));
        }
        ast.default_padded_argc.insert(ExprId(call as u32), written);
        ast.exprs[call] = Expr::Call { callee, args };
    }
}

/// The namespaces whose spelling still means the builtin everywhere in
/// the program.
fn live_namespaces(ast: &Ast) -> Vec<&'static str> {
    let bound = bound_names(ast);
    if bound.contains("undefined") || global_object_escapes(ast) || spells_eval(ast) {
        return Vec::new();
    }
    let mut off: HashSet<&str> = HashSet::new();
    for e in &ast.exprs {
        let target = match e {
            Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => *target,
            Expr::Delete { expr } => *expr,
            _ => continue,
        };
        match ast.get_expr(strip_as(ast, target)) {
            Expr::Ident(n) => {
                off.insert(n);
            }
            Expr::Member { obj, name } if is_this(ast.get_expr(strip_as(ast, *obj))) => {
                off.insert(name);
            }
            _ => {}
        }
    }
    (NAMESPACES.into_iter())
        .filter(|n| !bound.contains(*n) && !off.contains(n))
        .collect()
}

/// `(Object as any) = …` writes the name as surely as the bare form.
fn strip_as(ast: &Ast, mut id: ExprId) -> ExprId {
    while let Expr::As { expr, .. } = ast.get_expr(id) {
        id = *expr;
    }
    id
}

fn is_this(e: &Expr) -> bool {
    matches!(e, Expr::This) || matches!(e, Expr::Ident(n) if n == TOPLEVEL_THIS || n == FN_THIS)
}

/// Every name the program binds anywhere, scope-blind.
fn bound_names(ast: &Ast) -> HashSet<String> {
    let mut out = HashSet::new();
    super::delete_bare_name::collect_declared_names(&ast.stmts, &mut out);
    collect_more_bindings(&ast.stmts, &mut out);
    for e in &ast.exprs {
        if let Expr::ArrowFn { params, body, .. } = e {
            out.extend(params.iter().map(|p| p.name.clone()));
            super::delete_bare_name::collect_declared_names(body, &mut out);
            collect_more_bindings(body, &mut out);
        }
    }
    out
}

/// The bindings the shared collector leaves out: import specifiers,
/// ambient declarations, and a desugared class's name, which survives
/// only in its factory and method function names.
fn collect_more_bindings(stmts: &[Stmt], out: &mut HashSet<String>) {
    for s in stmts {
        match s {
            Stmt::ImportDecl {
                default,
                namespace,
                named,
                ..
            } => {
                out.extend(default.iter().chain(namespace).cloned());
                out.extend(named.iter().map(|(n, a)| a.as_ref().unwrap_or(n).clone()));
            }
            Stmt::AmbientDecl { name, .. } => {
                out.insert(name.clone());
            }
            Stmt::FnDecl { name, body, .. } => {
                if let Some(class) = name.strip_prefix("__new_") {
                    out.insert(class.to_string());
                } else if let Some(rest) = name.strip_prefix("__cm_")
                    && let Some((class, _)) = rest.split_once("__")
                {
                    out.insert(class.to_string());
                }
                collect_more_bindings(body, out);
            }
            _ => {
                for c in super::desugar_with::walk::stmt_children_ref(s) {
                    collect_more_bindings(core::slice::from_ref(c), out);
                }
            }
        }
    }
}

/// Some use of `globalThis` could reach one of the four names: any
/// use but reading another property off it. Two synthesized reads are
/// not escapes: a script's top-level `this` binding and the sloppy
/// `__this ?? globalThis` prologue — a write through either receiver
/// is caught by name in `live_namespaces`.
fn global_object_escapes(ast: &Ast) -> bool {
    let mut benign: HashSet<ExprId> = HashSet::new();
    for e in &ast.exprs {
        match e {
            Expr::Member { obj, name }
                if is_global(ast, *obj)
                    && name != "globalThis"
                    && !NAMESPACES.contains(&name.as_str()) =>
            {
                benign.insert(*obj);
            }
            Expr::Nullish { lhs, rhs } if matches!(ast.get_expr(*lhs), Expr::Ident(n) if n == FN_THIS) =>
            {
                benign.insert(*rhs);
            }
            _ => {}
        }
    }
    for s in &ast.stmts {
        if let Stmt::LetDecl { name, init, .. } = s
            && name == TOPLEVEL_THIS
        {
            benign.insert(*init);
        }
    }
    (0..ast.exprs.len())
        .map(|i| ExprId(i as u32))
        .any(|id| is_global(ast, id) && !benign.contains(&id))
}

fn is_global(ast: &Ast, id: ExprId) -> bool {
    matches!(ast.get_expr(id), Expr::Ident(n) if n == "globalThis")
}

fn spells_eval(ast: &Ast) -> bool {
    (ast.exprs.iter()).any(|e| matches!(e, Expr::Ident(n) if n == "eval"))
}

#[cfg(test)]
#[path = "apply_args_builtin_tests.rs"]
mod tests;
