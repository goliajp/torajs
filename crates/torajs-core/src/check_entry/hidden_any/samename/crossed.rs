//! The classes an instance of a held tree crosses into.

use std::collections::{HashMap, HashSet};

use super::super::value_places::{Into, Place, into};
use super::base;
use crate::ast::{Ast, ExprId};
use crate::ast_throw_info::elem_ann;
use crate::check::Type;
use crate::check_type_ann::strip_nullable;

/// The classes outside `tree` a value typed with a class of `tree`, or
/// an array of them at any depth, is handed to a place of: a binding, a
/// return or a slot annotated or typed with that class, or an array of
/// it at the same depth (`const ns: N[] = ps` hands each `P` of `ps` to
/// the `N` slots `ns` reads).
pub(super) fn crossed_into(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    places: &HashMap<ExprId, Place>,
    tree: &HashSet<String>,
) -> HashSet<String> {
    let class = |c: &str| {
        let c = base(strip_nullable(c).trim());
        (ast.class_parents.contains_key(c) && !tree.contains(c)).then(|| c.to_string())
    };
    let ann = |t: &Type, a: &str| class(&elem_of_ann(ast, t, a)?);
    let slot = |t: &Type, s: &Type| match elem_of_type(t, s)? {
        Type::ClassRef(c) => class(c),
        _ => None,
    };
    (0..ast.exprs.len())
        .map(|i| ExprId(i as u32))
        .filter_map(|e| types.get(&e).filter(|t| in_tree(t, tree)).map(|t| (e, t)))
        .filter_map(|(e, t)| match places.get(&e)? {
            Place::Bind(Some(a)) | Place::Ret(Some(a)) => ann(t, a),
            Place::Expr(p) => match into(ast, types, *p, e) {
                Into::Ann(a) => ann(t, a),
                Into::Slot(Some(s)) => slot(t, s),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// Whether `t` is a class of `tree`, or null, or an array of them at
/// any depth.
fn in_tree(t: &Type, tree: &HashSet<String>) -> bool {
    match t {
        Type::ClassRef(c) => tree.contains(base(c)),
        Type::Nullable(t) | Type::Array(t) => in_tree(t, tree),
        _ => false,
    }
}

/// The annotation `a` spells for the elements of a value typed `t`
/// as deep as `t`'s arrays go.
fn elem_of_ann(ast: &Ast, t: &Type, a: &str) -> Option<String> {
    match t {
        Type::Array(e) => elem_of_ann(ast, e, &elem_ann(ast, a)?),
        _ => Some(a.to_string()),
    }
}

/// The slot type `s` takes the elements of a value typed `t` as, as
/// deep as `t`'s arrays go.
fn elem_of_type<'a>(t: &Type, s: &'a Type) -> Option<&'a Type> {
    match (t, s) {
        (Type::Array(e), Type::Array(se)) => elem_of_type(e, se),
        (Type::Array(_), _) => None,
        _ => Some(s),
    }
}
