//! A direct call of a built-in module's export lowers to the runtime
//! helper itself.
//!
//! A built-in module loads as a synthesized module whose every export
//! is a function forwarding its parameters to the runtime namespace
//! (`modules::load_builtin`). Calling one of them by its imported
//! binding is the same call as calling the namespace method, so the
//! call site is rewritten to `<namespace>.<export>(…)`, the form the
//! checker and the lowering know directly. So is a method call through
//! an object made of such functions — the module's namespace object
//! (`import * as fs`) or its default export (`import fs from`). A use
//! as a value keeps the function; a wrapper or an object nothing reads
//! any more is dropped.
//!
//! A wrapper is recognized by its shape rather than by a table: a
//! top-level function, declared once and parsed from a built-in
//! module's source, whose whole body passes its parameters, in order,
//! to a method of a reserved runtime namespace. A function the program
//! wrote in that shape is its own and stays as written.
//!
//! Only the module's own objects are rewritten or dropped: a namespace
//! object, and the default export a built-in module evaluated before
//! any importer could read it. An object the program built itself may
//! read a binding still in its temporal dead zone, which evaluating it
//! (or reading it before its declaration) must throw for. A direct
//! eval may read or write any of them by name, so with one in the
//! program nothing is dropped and only a namespace object's fields
//! count as fixed.
//!
//! Only a reference that resolves to the top-level binding is
//! rewritten: the free-variable walk the resolver scopes module names
//! with decides it, so a parameter, a nested declaration, a class
//! member's binding or a catch parameter of the same name keeps its
//! own meaning.

use super::super::{Ast, Expr, ExprId, Stmt, foreign_ref_sites};
use crate::modules::load_builtin::is_reserved_namespace;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

mod aliases;

/// The runtime call a wrapper stands for: its namespace and method.
type Target = (String, String);

/// A top-level `const` bound to an object literal whose fields read
/// wrappers.
struct Object {
    /// Field name → the wrapper it holds.
    fields: HashMap<String, String>,
    /// Whether nothing but a member call or read can reach the object,
    /// so a field still holds its wrapper whenever it is called.
    sealed: bool,
    /// Whether evaluating the literal does nothing but read wrappers
    /// and other such objects, so dropping it unread changes nothing.
    pure: bool,
}

pub fn lower_builtin_wrapper_calls(
    ast: &mut Ast,
    builtin_exprs: &[Range<usize>],
) -> Result<(), String> {
    let inlined = aliases::inline(ast, builtin_exprs);
    lower_wrapper_calls(ast, builtin_exprs);
    aliases::finish(ast, &inlined)
}

fn lower_wrapper_calls(ast: &mut Ast, builtin_exprs: &[Range<usize>]) {
    let mut wrappers = wrappers(ast, builtin_exprs);
    if wrappers.is_empty() {
        return;
    }
    let eval = has_direct_eval(ast);
    let mut objects = objects(ast, &wrappers, builtin_exprs);
    let names: HashSet<String> = wrappers.keys().chain(objects.keys()).cloned().collect();
    let sites = top_sites(ast, &names);
    let shape = Shape::of(ast);
    // a wrapper something writes does not always hold itself
    wrappers.retain(|w, _| !sites.iter().any(|(s, n)| n == w && shape.written(*s)));
    for (o, obj) in objects.iter_mut() {
        obj.fields.retain(|_, w| wrappers.contains_key(w));
        let exotic = ast.namespace_bindings.contains_key(o);
        let only_member_reads = (sites.iter()).all(|(s, n)| n != o || shape.member_read(*s));
        obj.sealed = exotic || (!eval && obj.sealed && only_member_reads);
    }
    for (site, name) in &sites {
        rewrite_site(ast, &shape, &wrappers, &objects, *site, name);
    }
    if !eval {
        drop_unread(ast, &wrappers, &objects);
    }
}

/// Rewrite the reference `site` to `name` when it is the callee of a
/// wrapper call or the receiver of a call of a sealed object's field.
fn rewrite_site(
    ast: &mut Ast,
    shape: &Shape,
    wrappers: &HashMap<String, Target>,
    objects: &HashMap<String, Object>,
    site: ExprId,
    name: &str,
) {
    if let Some((ns, method)) = wrappers.get(name) {
        if shape.callees.contains(&site) {
            let obj = ast.add_expr(Expr::Ident(ns.clone()));
            ast.exprs[site.0 as usize] = Expr::Member {
                obj,
                name: method.clone(),
            };
        }
        return;
    }
    let Some(obj) = objects.get(name).filter(|o| o.sealed) else {
        return;
    };
    let Some(&member) = shape.member_of.get(&site) else {
        return;
    };
    let Expr::Member { name: field, .. } = ast.get_expr(member) else {
        return;
    };
    let Some((ns, method)) = (obj.fields.get(field)).and_then(|w| wrappers.get(w)) else {
        return;
    };
    if shape.callees.contains(&member) {
        let (ns, method) = (ns.clone(), method.clone());
        ast.exprs[site.0 as usize] = Expr::Ident(ns);
        ast.exprs[member.0 as usize] = Expr::Member {
            obj: site,
            name: method,
        };
    }
}

/// Whether the program calls `eval` directly anywhere, a module copy
/// no statement reaches included.
fn has_direct_eval(ast: &Ast) -> bool {
    (ast.exprs.iter()).any(|e| {
        matches!(e, Expr::Call { callee, .. }
            if matches!(ast.get_expr(*callee), Expr::Ident(n) if n == "eval"))
    })
}

/// Drop every pure object and every wrapper no reference resolving to
/// the top level reads, until none is left: an object dropped can be
/// the last reader of a wrapper or of another object.
fn drop_unread(
    ast: &mut Ast,
    wrappers: &HashMap<String, Target>,
    objects: &HashMap<String, Object>,
) {
    let pure: HashSet<&String> = (objects.iter())
        .filter(|(_, o)| o.pure)
        .map(|(n, _)| n)
        .collect();
    let names: HashSet<String> = wrappers
        .keys()
        .chain(pure.iter().copied())
        .cloned()
        .collect();
    loop {
        let read: HashSet<String> = top_sites(ast, &names).into_iter().map(|(_, n)| n).collect();
        let gone: Vec<bool> = (ast.stmts.iter())
            .map(|s| match s {
                Stmt::FnDecl { name, .. } => wrappers.contains_key(name) && !read.contains(name),
                Stmt::LetDecl { name, .. } => pure.contains(name) && !read.contains(name),
                _ => false,
            })
            .collect();
        if !gone.contains(&true) {
            return;
        }
        drop_stmts(ast, &gone);
    }
}

/// Take out the statements `gone` marks, tombstoning their expressions
/// as the resolver's dead-copy sweep does for every module statement it
/// drops: no later whole-arena pass may read them back.
fn drop_stmts(ast: &mut Ast, gone: &[bool]) {
    let mut dead: Vec<ExprId> = Vec::new();
    for (s, _) in ast.stmts.iter().zip(gone).filter(|(_, g)| **g) {
        match s {
            Stmt::LetDecl { name, init, .. } => {
                ast.namespace_bindings.remove(name);
                dead.push(*init);
            }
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
    // the shapes a wrapper and a pure object are built of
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

/// Each `Ident` site in the program's statements naming one of `names`
/// whose reference resolves to the top level, with that name. The
/// arena also holds the expressions of module copies no statement
/// reaches; the walk never sees them.
fn top_sites(ast: &Ast, names: &HashSet<String>) -> Vec<(ExprId, String)> {
    (ast.stmts.iter())
        .flat_map(|s| foreign_ref_sites(ast, s, names))
        .filter_map(|e| match ast.get_expr(e) {
            Expr::Ident(n) => Some((e, n.clone())),
            _ => None,
        })
        .collect()
}

/// Where each node sits in its parent, as far as the rewrite asks.
struct Shape {
    callees: HashSet<ExprId>,
    /// A member access's receiver → the access.
    member_of: HashMap<ExprId, ExprId>,
    writes: HashSet<ExprId>,
    /// The receiver of a member or index access something writes. A
    /// compound or logical assignment reads a copy of its target that
    /// shares the receiver, so the receiver is what says it.
    written_receivers: HashSet<ExprId>,
}

impl Shape {
    fn of(ast: &Ast) -> Shape {
        let mut shape = Shape {
            callees: HashSet::new(),
            member_of: HashMap::new(),
            writes: HashSet::new(),
            written_receivers: HashSet::new(),
        };
        for (i, e) in ast.exprs.iter().enumerate() {
            let target = match e {
                Expr::Call { callee, .. } => {
                    shape.callees.insert(*callee);
                    continue;
                }
                Expr::Member { obj, .. } => {
                    shape.member_of.insert(*obj, ExprId(i as u32));
                    continue;
                }
                Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => *target,
                Expr::Delete { expr } => *expr,
                _ => continue,
            };
            shape.writes.insert(target);
            if let Expr::Member { obj, .. } | Expr::Index { obj, .. } = ast.get_expr(target) {
                shape.written_receivers.insert(*obj);
            }
        }
        shape
    }

    fn written(&self, site: ExprId) -> bool {
        self.writes.contains(&site)
    }

    /// Whether `site` is the receiver of member accesses that only read.
    fn member_read(&self, site: ExprId) -> bool {
        self.member_of.contains_key(&site) && !self.written_receivers.contains(&site)
    }
}

/// Every wrapper, by name, that no other top-level statement declares.
fn wrappers(ast: &Ast, builtin_exprs: &[Range<usize>]) -> HashMap<String, Target> {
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
fn objects(
    ast: &Ast,
    wrappers: &HashMap<String, Target>,
    builtin_exprs: &[Range<usize>],
) -> HashMap<String, Object> {
    let consts: HashSet<&String> = (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::LetDecl {
                name,
                mutable: false,
                is_var: false,
                ..
            } => Some(name),
            _ => None,
        })
        .collect();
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
        let (mut held, mut plain, mut pure) = (HashMap::new(), true, true);
        for (key, v) in fields {
            let value = match ast.get_expr(*v) {
                Expr::Ident(n) => Some(n),
                _ => None,
            };
            pure &= value.is_some_and(|n| wrappers.contains_key(n) || consts.contains(n));
            // a parser-synthesized key (`__spread__`, `__getter_x`, …)
            // is not a data property of that name
            let key = key.as_str().filter(|k| exotic || !k.starts_with("__"));
            plain &= key.is_some() && value.is_some_and(|n| wrappers.contains_key(n));
            if let (Some(k), Some(n)) = (key, value)
                && wrappers.contains_key(n)
            {
                held.insert(k.to_string(), n.clone());
            }
        }
        if !held.is_empty() {
            let obj = Object {
                fields: held,
                sealed: plain,
                pure,
            };
            out.insert(name.clone(), obj);
        }
    }
    out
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
            p.default.is_none()
                && !p.is_rest
                && matches!(ast.get_expr(*a), Expr::Ident(n) if *n == p.name)
        });
    let reserved = is_reserved_namespace(ns) && in_builtin(builtin_exprs, *call);
    (forwards && reserved).then(|| (name.clone(), (ns.clone(), method.clone())))
}
