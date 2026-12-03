//! The objects a call is rewritten through and that are dropped once
//! unread: a namespace object, and a built-in module's object literal.
//!
//! The module object of a built-in module written in TypeScript
//! (`path`) holds the module's own top-level functions, is bound under
//! more than one name (`export default __path`, `export { __path as
//! posix }`), and may carry an accessor that returns the object itself
//! (`get posix() { return __path; }`). A method call through it, sealed,
//! is a direct call of the function its field holds.
//!
//! A field may also hold another object of a built-in module's own
//! source (`fs.promises`, `fs.constants`); a read of it, sealed, reads
//! that object's binding.

use super::{Shape, Target, in_builtin};
use crate::ast::{Ast, Expr, ExprId, PropKey, Stmt, top_ref_frames};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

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
    /// The properties an accessor of the object reads as the object
    /// itself, and the sites of those reads in its literal.
    pub(super) self_props: Vec<String>,
    pub(super) self_sites: Vec<ExprId>,
}

/// Every namespace object, and every top-level `const` bound to an
/// object literal a built-in module evaluated, with a field holding a
/// wrapper or one of the module's own functions.
pub(super) fn objects(
    ast: &Ast,
    wrappers: &HashMap<String, Target>,
    fns: &HashSet<String>,
    builtin_exprs: &[Range<usize>],
) -> HashMap<String, Object> {
    let callable = |n: &String| wrappers.contains_key(n) || fns.contains(n);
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
        let (mut held, mut plain, mut pure) = (HashMap::new(), true, true);
        let (mut nested, mut own) = (HashMap::new(), HashSet::new());
        let (mut self_props, mut self_sites) = (Vec::new(), Vec::new());
        for (key, v) in fields {
            if !exotic && let Some((prop, site)) = self_getter(ast, key, *v, name) {
                held.remove(prop);
                self_props.push(prop.to_string());
                self_sites.push(site);
                continue;
            }
            let value = match ast.get_expr(*v) {
                Expr::Ident(n) => Some(n),
                _ => None,
            };
            pure &= value.is_some_and(|n| callable(n) || consts.contains(n));
            // a parser-synthesized key (`__spread__`, `__getter_x`, …)
            // is not a data property of that name
            let key = key.as_str().filter(|k| exotic || !k.starts_with("__"));
            plain &= key.is_some() && value.is_some();
            own.extend(key.map(str::to_string));
            // a later field of the same name is the one the object holds
            match (key, value) {
                (Some(k), Some(n)) if callable(n) => {
                    held.insert(k.to_string(), n.clone());
                    nested.remove(k);
                }
                (Some(k), Some(n)) if module_objects.contains(n) => {
                    nested.insert(k.to_string(), n.clone());
                    held.remove(k);
                }
                (Some(k), _) => {
                    held.remove(k);
                    nested.remove(k);
                }
                _ => {}
            }
        }
        // an accessor's property is not the data field of that name
        held.retain(|k, _| !self_props.contains(k));
        nested.retain(|k, _| !self_props.contains(k));
        if !held.is_empty() {
            let obj = Object {
                fields: held,
                nested,
                own,
                sealed: plain,
                pure,
                self_props,
                self_sites,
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
pub(super) fn module_aliases(ast: &Ast, builtin_exprs: &[Range<usize>]) -> HashSet<String> {
    let held = module_objects(ast, builtin_exprs);
    (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::LetDecl { name, init, .. }
                if held.contains(name)
                    && matches!(ast.get_expr(*init), Expr::Ident(_) | Expr::UndefSlot(_)) =>
            {
                Some(name.clone())
            }
            _ => None,
        })
        .collect()
}

/// Every top-level function, declared once, that a field of a top-level
/// `const` object literal of a built-in module's source holds by name.
/// None when a built-in module's source reads `this` anywhere: only a
/// function that does not see its receiver is the same call made
/// directly.
pub(super) fn module_fns(
    ast: &Ast,
    builtin_exprs: &[Range<usize>],
    declared: &HashMap<&String, usize>,
) -> HashSet<String> {
    let reads_this = (builtin_exprs.iter())
        .flat_map(|r| ast.exprs[r.clone()].iter())
        .any(|e| matches!(e, Expr::This));
    if reads_this {
        return HashSet::new();
    }
    let fn_decls: HashSet<&String> = (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::FnDecl { name, .. } if declared.get(name) == Some(&1) => Some(name),
            _ => None,
        })
        .collect();
    let mut out = HashSet::new();
    for s in &ast.stmts {
        let Stmt::LetDecl {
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
        if !in_builtin(builtin_exprs, *init) {
            continue;
        }
        for (_, v) in fields {
            if let Expr::Ident(n) = ast.get_expr(*v)
                && fn_decls.contains(n)
            {
                out.insert(n.clone());
            }
        }
    }
    out
}

/// The property a field `(key, v)` of the object literal bound to
/// `name` reads through an accessor whose whole body returns `name`,
/// with the site of that read.
pub(super) fn self_getter<'a>(
    ast: &Ast,
    key: &'a PropKey,
    v: ExprId,
    name: &str,
) -> Option<(&'a str, ExprId)> {
    let prop = key.as_str()?.strip_prefix("__getter_")?;
    let Expr::ArrowFn { params, body, .. } = ast.get_expr(v) else {
        return None;
    };
    let ([], [Stmt::Return(Some(ret))]) = (params.as_slice(), body.as_slice()) else {
        return None;
    };
    matches!(ast.get_expr(*ret), Expr::Ident(n) if n == name).then_some((prop, *ret))
}

/// Each top-level `const` of a built-in module's source bound to one of
/// `objects` by name (`export default __path` binds the default under
/// a second name), with the object it names in the end.
pub(super) fn aliases(
    ast: &Ast,
    builtin_exprs: &[Range<usize>],
    objects: &HashSet<String>,
) -> Vec<(String, String, ExprId)> {
    let mut root: HashMap<&String, &String> = HashMap::new();
    let mut out = Vec::new();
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
        let Expr::Ident(of) = ast.get_expr(*init) else {
            continue;
        };
        if !in_builtin(builtin_exprs, *init) {
            continue;
        }
        let of = match root.get(of) {
            Some(r) => *r,
            None if objects.contains(of) => of,
            None => continue,
        };
        root.insert(name, of);
        out.push((name.clone(), of.clone(), *init));
    }
    out
}

/// The receiver of the member access a reference `site` to an object
/// is read through, past every read of a property whose accessor
/// returns the object itself (`path.posix.join`), with those reads;
/// `None` when the object, or such a read of it, is used any other way.
pub(super) fn receiver(
    ast: &Ast,
    shape: &Shape,
    self_props: &[String],
    site: ExprId,
) -> Option<(ExprId, Vec<ExprId>)> {
    let (mut at, mut through) = (site, Vec::new());
    loop {
        if !shape.member_read(at) {
            return None;
        }
        let member = shape.member_of[&at];
        match ast.get_expr(member) {
            Expr::Member { name, .. } if self_props.contains(name) => {
                through.push(member);
                at = member;
            }
            _ => return Some((at, through)),
        }
    }
}

/// Each reference site to one of `objects` with the names of `fns` a
/// frame around it binds, where any does: a call there cannot name the
/// function directly.
pub(super) fn shadowed_fns(
    ast: &Ast,
    objects: &[String],
    fns: &HashSet<String>,
) -> HashMap<ExprId, Vec<String>> {
    let mut out = HashMap::new();
    if fns.is_empty() {
        return out;
    }
    for s in &ast.stmts {
        top_ref_frames(ast, s, objects, &mut |site, bound| {
            let hit: Vec<String> = (bound.iter())
                .filter(|b| fns.contains(*b))
                .cloned()
                .collect();
            if !hit.is_empty() {
                out.insert(site, hit);
            }
        });
    }
    out
}
