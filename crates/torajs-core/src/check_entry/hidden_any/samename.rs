//! The classes a field widened by name (`super::obj_fields`) leaves as
//! they are.
//!
//! A store of an `any` value through a receiver typed as class `H`
//! writes the slot of whatever object the receiver holds. That object
//! is an instance of `H`'s hierarchy unless a value of any kind entered
//! a slot typed with the hierarchy somewhere, and an instance of an
//! unrelated class `L` is among the values it may be only if `L`'s
//! instances are handed to a slot of another type somewhere (`any`,
//! `unknown`, an interface, a union, an array or object literal, a
//! callback). When either does not happen, `L`'s same-named field holds
//! only what its own stores give it, and keeps its declared type.
//!
//! Both questions are read off the places the expressions' values go
//! and a round's types; a place neither can read answers "yes".

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::type_parts::{Part, any_part};
use super::value_places::{Into, Place, into, places};
use crate::ast::type_ann::nullish::strip_nullish;
use crate::ast::{Ast, Expr, ExprId, PropKey, Stmt};
use crate::ast_throw_info::{elem_ann, unalias};
use crate::check::Type;

/// The classes of a program whose field of the name stored a value of
/// any kind through receivers of the classes `owners` keeps its type,
/// `types` and `crossings` (`Ast::class_crossings`) being a round's.
pub(super) fn kept(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    owners: &HashSet<String>,
    crossings: &BTreeMap<String, BTreeSet<String>>,
) -> HashSet<String> {
    let classes: Vec<&String> = ast.class_parents.keys().collect();
    let tree = |c: &str| -> HashSet<String> {
        let root = root_of(ast, c);
        (classes.iter())
            .filter(|k| root_of(ast, k) == root)
            .map(|k| (*k).clone())
            .collect()
    };
    let places = places(ast);
    let mut held: HashSet<String> = owners.iter().flat_map(|o| tree(o)).collect();
    // a held receiver writes the slot of an instance crossed into it, a
    // receiver held instances crossed into reads theirs: a crossing
    // either end of which is held widens the trees of both ends (the
    // checker noted each crossing, at any depth of any type handing it)
    loop {
        let more: HashSet<String> = (crossings.iter())
            .filter(|(to, from)| held.contains(*to) || from.iter().any(|f| held.contains(f)))
            .flat_map(|(to, from)| from.iter().chain([to]).flat_map(|c| tree(c.as_str())))
            .filter(|c| !held.contains(c))
            .collect();
        if more.is_empty() {
            break;
        }
        held.extend(more);
    }
    let named = naming(ast, &held);
    let entered = entered_by_call(ast, &places, &named) || any_entered(ast, types, &places, &named);
    let mut out = HashSet::new();
    for c in classes.iter().copied() {
        if held.contains(c) || out.contains(c) {
            continue;
        }
        let t = tree(c);
        if !entered || !handed_on(ast, types, &places, &t) {
            out.extend(t);
        }
    }
    out
}

/// The classes of `tree`, and every type declaration (a class, an
/// interface, an alias) a member of which names one of them, at any
/// depth: an annotation naming one of these names a class of `tree`
/// through it (`interface Box { h: H }` names `H` in `b: Box`).
fn naming(ast: &Ast, tree: &HashSet<String>) -> HashSet<String> {
    let mut decls: Vec<(String, Vec<String>)> = Vec::new();
    crate::ast::walk_stmts(&ast.stmts, &mut |s| {
        if let Stmt::TypeDecl { name, fields, .. } = s {
            decls.push((
                name.clone(),
                fields.iter().map(|(_, a)| a.clone()).collect(),
            ));
        }
    });
    let mut out = tree.clone();
    loop {
        let before = out.len();
        for (name, anns) in &decls {
            if !out.contains(name) && anns.iter().any(|a| ann_mentions(a, &out)) {
                out.insert(name.clone());
            }
        }
        if out.len() == before {
            return out;
        }
    }
}

/// The values of the members of the object literals a class kept for
/// the member's name (`kept`) is laid out from: a literal written where
/// a binding, a parameter's default or a return is annotated with the
/// class (`let o: L = { f: .. }`), or as an element of an array literal
/// written where one is annotated with an array of the class
/// (`const xs: L[] = [{ f: .. }]`).
pub(super) fn layout_values(
    ast: &Ast,
    kept: &HashMap<PropKey, HashSet<String>>,
) -> HashSet<ExprId> {
    let mut out = HashSet::new();
    if kept.values().all(HashSet::is_empty) {
        return out;
    }
    let places = places(ast);
    for (i, e) in ast.exprs.iter().enumerate() {
        let Expr::ObjectLit { fields } = e else {
            continue;
        };
        let Some(a) = layout_ann(ast, &places, ExprId(i as u32)) else {
            continue;
        };
        let class = base(unalias(ast, &a));
        out.extend(
            (fields.iter())
                .filter(|(k, _)| kept.get(k).is_some_and(|cs| cs.contains(class)))
                .map(|(_, v)| *v),
        );
    }
    out
}

/// The annotation the value `e` is laid out from where it is written.
fn layout_ann(ast: &Ast, places: &HashMap<ExprId, Place>, e: ExprId) -> Option<String> {
    match places.get(&e)? {
        Place::Bind(Some(a)) | Place::Ret(Some(a)) => Some(a.clone()),
        Place::Expr(p) if matches!(ast.get_expr(*p), Expr::Array(_)) => {
            elem_ann(ast, &layout_ann(ast, places, *p)?)
        }
        _ => None,
    }
}

/// Whether a function some caller may reach without a call the checker
/// types takes a parameter typed with a class of `tree`: a method, a
/// closure or another compiler-made function, or a function read as a
/// value, whose arguments a boxed entry converts from values of any
/// kind. A method's receiver and `new.target`, and the parameters of a
/// method's all-`any` twin, are not among them.
fn entered_by_call(ast: &Ast, places: &HashMap<ExprId, Place>, tree: &HashSet<String>) -> bool {
    let read: HashSet<&str> = (ast.exprs.iter().enumerate())
        .filter_map(|(i, e)| match e {
            Expr::Ident(n) => Some((ExprId(i as u32), n.as_str())),
            _ => None,
        })
        .filter(|(e, _)| match places.get(e) {
            Some(Place::Expr(p)) => {
                !matches!(ast.get_expr(*p), Expr::Call { callee, .. } if callee == e)
            }
            _ => true,
        })
        .map(|(_, n)| n)
        .collect();
    let mut hit = false;
    crate::ast::walk_stmts(&ast.stmts, &mut |s| {
        let Stmt::FnDecl { name, params, .. } = s else {
            return;
        };
        let dynamic = (name.starts_with("__") && !name.starts_with("__cmany_"))
            || read.contains(name.as_str());
        hit |= dynamic
            && (params.iter())
                .filter(|p| !matches!(p.name.as_str(), "__this" | "__env" | "__new_target"))
                .any(|p| p.type_ann.as_deref().is_none_or(|a| ann_mentions(a, tree)));
    });
    hit
}

/// Whether some value typed `any` enters a place typed with a class of
/// `tree`.
fn any_entered(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    places: &HashMap<ExprId, Place>,
    tree: &HashSet<String>,
) -> bool {
    let named = |t: &Type| mentions(t, tree);
    (0..ast.exprs.len()).map(|i| ExprId(i as u32)).any(|e| {
        if !types.get(&e).is_some_and(carries_any) {
            return false;
        }
        match places.get(&e) {
            None | Some(Place::Other) => true,
            Some(Place::Drop) | Some(Place::Bind(None)) => false,
            Some(Place::Bind(Some(a))) => ann_mentions(a, tree),
            Some(Place::Ret(a)) => a.as_deref().is_none_or(|a| ann_mentions(a, tree)),
            Some(Place::Expr(p)) => match into(ast, types, *p, e) {
                Into::Read => false,
                Into::Slot(Some(t)) | Into::Builtin(t) => named(t),
                Into::Ann(a) => ann_mentions(a, tree),
                Into::Slot(None) | Into::Unknown => true,
                Into::Through => types.get(p).is_none_or(|t| named(t) && !carries_any(t)),
            },
        }
    })
}

/// Whether some value typed with a class of `tree` is handed to a
/// place of another type.
fn handed_on(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    places: &HashMap<ExprId, Place>,
    tree: &HashSet<String>,
) -> bool {
    (0..ast.exprs.len()).map(|i| ExprId(i as u32)).any(|e| {
        let Some(t) = types.get(&e).filter(|t| mentions(t, tree)) else {
            return false;
        };
        // a container of the instances keeps them only where its own
        // type goes unchanged
        let same = |s: &Type| {
            if is_of(t, tree) {
                is_of(s, tree)
            } else {
                s == t
            }
        };
        let same_ann = |a: &str| ann_same(ast, t, a, tree);
        match places.get(&e) {
            None | Some(Place::Other) | Some(Place::Ret(None)) => true,
            Some(Place::Drop) | Some(Place::Bind(None)) => false,
            Some(Place::Bind(Some(a))) | Some(Place::Ret(Some(a))) => !same_ann(a),
            Some(Place::Expr(p)) => match into(ast, types, *p, e) {
                Into::Read => false,
                Into::Slot(Some(s)) => !same(s),
                Into::Ann(a) => !same_ann(a),
                Into::Slot(None) | Into::Builtin(_) | Into::Unknown => true,
                Into::Through => types.get(p).is_none_or(|s| !same(s)),
            },
        }
    })
}

/// Whether a value typed `t` may hold a value of any kind: an `any`
/// part it hands on (a function's result, never its parameters).
fn carries_any(t: &Type) -> bool {
    *t == Type::Any || any_part(t, |p, k| k == Part::Held && carries_any(p))
}

/// Whether `t` names a class of `tree`, at any depth.
fn mentions(t: &Type, tree: &HashSet<String>) -> bool {
    match t {
        Type::ClassRef(c) => tree.contains(base(c)),
        _ => any_part(t, |p, _| mentions(p, tree)),
    }
}

/// Whether `t` is a class of `tree`, or null.
fn is_of(t: &Type, tree: &HashSet<String>) -> bool {
    match t {
        Type::ClassRef(c) => tree.contains(base(c)),
        Type::Nullable(t, _) => is_of(t, tree),
        _ => false,
    }
}

/// Whether the annotation `a` spells a class of `tree`, or null.
fn ann_is(a: &str, tree: &HashSet<String>) -> bool {
    tree.contains(base(strip_nullish(a).trim()))
}

/// Whether a value typed `t`, a class of `tree` or an array of them at
/// any depth, keeps its type in a slot the annotation `a` spells.
fn ann_same(ast: &Ast, t: &Type, a: &str, tree: &HashSet<String>) -> bool {
    match t {
        Type::Array(e) => elem_ann(ast, a).is_some_and(|ea| ann_same(ast, e, &ea, tree)),
        _ => is_of(t, tree) && ann_is(a, tree),
    }
}

/// Whether the annotation `a` names a class of `tree` anywhere in it.
fn ann_mentions(a: &str, tree: &HashSet<String>) -> bool {
    crate::ast::desugar_names::names_in(a).any(|w| tree.contains(w))
}

fn base(c: &str) -> &str {
    c.split('<').next().unwrap_or(c)
}

fn root_of<'a>(ast: &'a Ast, mut c: &'a str) -> &'a str {
    while let Some(Some(p)) = ast.class_parents.get(c) {
        c = p;
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_desugared_class_is_mentioned_whole() {
        let tree: HashSet<String> = ["__Gen%g".to_string()].into_iter().collect();
        assert!(ann_mentions("Array<__Gen%g>", &tree));
        assert!(!ann_mentions("__Gen%gg", &tree));
        let parts: HashSet<String> = ["g", "__Gen"].map(String::from).into_iter().collect();
        assert!(!ann_mentions("__Gen%x[]", &parts));
    }
}
