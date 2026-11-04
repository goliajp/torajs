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
//! object, and the default export object a built-in module's own source
//! built. An object the program built itself may read a binding still
//! in its temporal dead zone, which evaluating it (or reading it before
//! its declaration) must throw for. A read of a member the default
//! export does not hold reaches an inherited one, which sees the object
//! as its `this` and may write it. A direct eval may read or write any
//! of them by name, so with one in the program nothing is dropped and
//! only a namespace object's fields count as fixed.
//!
//! Only a reference that resolves to the top-level binding is
//! rewritten: the free-variable walk the resolver scopes module names
//! with decides it, so a parameter, a nested declaration, a class
//! member's binding or a catch parameter of the same name keeps its
//! own meaning.

use super::super::{Ast, Expr, ExprId, Stmt, foreign_ref_sites};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

mod recognize;
mod self_hosted;

use recognize::{Object, Target, aliases, objects, wrappers};

pub fn lower_builtin_wrapper_calls(ast: &mut Ast, builtin_exprs: &[Range<usize>]) {
    let Some(mut dropped) = lower_once(ast, builtin_exprs) else {
        return;
    };
    // an object dropped can have been the last value read of another
    // one (`fs`'s default export holding `fs.promises`), which only
    // member reads reach from then on
    while dropped {
        dropped = lower_once(ast, builtin_exprs).unwrap_or(false);
    }
    self_hosted::route_self_hosted(ast);
}

/// One rewrite over the program as it stands, and whether it dropped
/// anything; `None` when the program holds no wrapper.
fn lower_once(ast: &mut Ast, builtin_exprs: &[Range<usize>]) -> Option<bool> {
    let mut wrappers = wrappers(ast, builtin_exprs);
    if wrappers.is_empty() {
        return None;
    }
    let eval = has_direct_eval(ast);
    let mut objects = objects(ast, &wrappers, builtin_exprs);
    let names: HashSet<String> = wrappers.keys().chain(objects.keys()).cloned().collect();
    let sites = top_sites(ast, &names);
    let shape = Shape::of(ast);
    // a wrapper something writes does not always hold itself
    wrappers.retain(|w, _| !sites.iter().any(|(s, n)| n == w && shape.written(*s)));
    for (o, obj) in objects.iter_mut() {
        let exotic = ast.namespace_bindings.contains_key(o);
        // a member the literal does not hold is inherited, and an
        // inherited getter or method sees the object as its `this`
        let own_reads = (sites.iter()).filter(|(_, n)| n == o).all(|(s, _)| {
            shape.member_read(*s)
                && (exotic
                    || shape
                        .member_name(ast, *s)
                        .is_some_and(|f| obj.own.contains(f)))
        });
        obj.fields.retain(|_, w| wrappers.contains_key(w));
        obj.sealed = exotic || (!eval && obj.sealed && own_reads);
    }
    for (site, name) in &sites {
        rewrite_site(ast, &shape, &wrappers, &objects, *site, name);
    }
    if eval {
        return Some(false);
    }
    let aliases = aliases(ast, builtin_exprs);
    Some(drop_unread(ast, &wrappers, &objects, &aliases))
}

/// Rewrite the reference `site` to `name` when it is the callee of a
/// wrapper call or the receiver of a call of a sealed object's field,
/// and a sealed object's field read to the module object it holds.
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
    // a read of a field holding another of the module's own objects
    // reads that object's binding, so this one need not be kept for it
    if let Some(inner) = obj.nested.get(field) {
        if !shape.callees.contains(&member) {
            ast.exprs[member.0 as usize] = Expr::Ident(inner.clone());
        }
        return;
    }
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

/// Drop every pure object, every alias of a module object and every
/// wrapper no reference resolving to the top level reads, until none
/// is left: an object dropped can be the last reader of a wrapper or
/// of another object. Answers whether anything went.
fn drop_unread(
    ast: &mut Ast,
    wrappers: &HashMap<String, Target>,
    objects: &HashMap<String, Object>,
    aliases: &HashSet<String>,
) -> bool {
    let pure: HashSet<&String> = (objects.iter())
        .filter(|(_, o)| o.pure)
        .map(|(n, _)| n)
        .chain(aliases)
        .collect();
    let names: HashSet<String> = wrappers
        .keys()
        .chain(pure.iter().copied())
        .cloned()
        .collect();
    // a `new` names its constructor by its spelling, not by an `Ident`
    // site: any such spelling anywhere keeps the name
    let constructed: Vec<String> = (ast.exprs.iter())
        .filter_map(|e| match e {
            Expr::New { class_name, .. } if names.contains(class_name) => Some(class_name.clone()),
            _ => None,
        })
        .collect();
    let mut dropped = false;
    loop {
        let mut read: HashSet<String> =
            top_sites(ast, &names).into_iter().map(|(_, n)| n).collect();
        read.extend(constructed.iter().cloned());
        let gone: Vec<bool> = (ast.stmts.iter())
            .map(|s| match s {
                Stmt::FnDecl { name, .. } => wrappers.contains_key(name) && !read.contains(name),
                Stmt::LetDecl { name, .. } => pure.contains(name) && !read.contains(name),
                _ => false,
            })
            .collect();
        if !gone.contains(&true) {
            return dropped;
        }
        drop_stmts(ast, &gone);
        dropped = true;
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

    /// The member name read off the receiver `site`.
    fn member_name<'a>(&self, ast: &'a Ast, site: ExprId) -> Option<&'a str> {
        match ast.get_expr(*self.member_of.get(&site)?) {
            Expr::Member { name, .. } => Some(name),
            _ => None,
        }
    }
}
