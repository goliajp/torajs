//! Where a widened array goes, and the stores a check refuses that a
//! widening answers.
//!
//! A binding's array is one object whichever binding holds it, and
//! the lanes cannot convert it without copying it (a copy that a later
//! element store through either binding would no longer reach), so a
//! binding initialized or assigned from a widened one takes the same
//! element type ([`follow`]).
//!
//! A check that refuses the program may refuse a store a widening
//! makes legal: an array literal of another kind stored into an
//! unannotated binding ([`super::extend`]), `null` / `undefined`
//! stored into an unannotated `T[]` binding by a method that writes
//! its elements (tsc reads a JS file without strict null checks, where
//! both belong to every type; into an annotated one it is TS2345), or
//! a `T[]` binding handed to a `(T | null)[]` parameter, which an
//! array admits by its element type (§7.2 has no conversion either
//! way). Each widens the binding's declaration to `__nullish(T)[]`
//! ([`refused`]), along with every binding that holds the same array,
//! before or after it.

use std::collections::{HashMap, HashSet};

use super::scope;
use crate::ast::type_ann::{array, kw};
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check::{Nullish, Type};
use crate::num_width::container_methods::{stores, written_positions};

/// The declarations by initializer: the written annotation of each.
pub(super) fn decls(ast: &Ast) -> HashMap<ExprId, Option<&str>> {
    let mut out = HashMap::new();
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::LetDecl { init, type_ann, .. } = s {
            out.insert(*init, type_ann.as_deref());
        }
        crate::ast_closure_param_tag::push_child_stmts(s, &mut stack);
    }
    out
}

/// The element of an annotation that spells an array of `number`,
/// `string` or `boolean`.
fn scalar_elem(ann: &str) -> Option<&str> {
    let el = array::array_elem_spelled(ann)?;
    matches!(el, kw::NUMBER | kw::STRING | kw::BOOLEAN).then_some(el)
}

/// Whether the declaration annotated `ann` may take `wider`: an
/// unannotated one, or one written as the array `wider` widens.
pub(super) fn admits(ann: Option<&str>, wider: &str) -> bool {
    let Some(ann) = ann else { return true };
    let Some(el) = scalar_elem(ann) else {
        return false;
    };
    let nullish_el = crate::ast::type_ann::nullish::spell_nullish(crate::check::Nullish::Both, el);
    wider == kw::ANY_ARRAY
        || crate::ast::type_ann::nullish::nullish_key(wider) == array::suffix_array(nullish_el)
}

/// Record `ann` for `init` unless it holds that one or a wider one;
/// true when it did. Two asks for the same element that admit
/// different nullish members take both; two for different elements
/// take `any[]`, which holds both kinds.
pub(super) fn ask(asks: &mut HashMap<ExprId, String>, init: ExprId, ann: String) -> bool {
    let key = crate::ast::type_ann::nullish::nullish_key(&ann);
    let (ann, wider) = match asks.get(&init) {
        None => (ann, true),
        Some(old) if *old == ann || old == kw::ANY_ARRAY => (ann, false),
        Some(old) if crate::ast::type_ann::nullish::nullish_key(old) == key => {
            let wider = *old != key;
            (key, wider)
        }
        Some(_) => (kw::any_array(), true),
    };
    if wider {
        asks.insert(init, ann);
    }
    wider
}

/// Each read of a binding by name that hands its array to declarations,
/// as their initializer or by a later store: (the read, those
/// declarations).
pub(super) fn alias_edges(
    ast: &Ast,
    decls: &HashMap<ExprId, Option<&str>>,
    uses: &HashMap<ExprId, HashSet<ExprId>>,
) -> Vec<(ExprId, Vec<ExprId>)> {
    let mut edges: Vec<(ExprId, Vec<ExprId>)> = Vec::new();
    for init in decls.keys() {
        if matches!(ast.get_expr(*init), Expr::Ident(_) | Expr::UndefSlot(_)) {
            edges.push((*init, vec![*init]));
        }
    }
    for e in &ast.exprs {
        if let Expr::Assign { target, value } = e
            && matches!(ast.get_expr(*value), Expr::Ident(_) | Expr::UndefSlot(_))
            && let Some(to) = uses.get(target)
        {
            edges.push((*value, to.iter().copied().collect()));
        }
    }
    edges
}

/// Give every declaration a widened one flows into by name, whether as
/// its initializer or by a later store, the widened element type; true
/// when one was new or widened further.
pub(super) fn follow(ast: &Ast, asks: &mut HashMap<ExprId, String>) -> bool {
    if asks.is_empty() {
        return false;
    }
    let decls = decls(ast);
    let uses = scope::bindings(ast);
    let edges = alias_edges(ast, &decls, &uses);
    let mut grew = false;
    let mut more = true;
    while more {
        more = false;
        for (read, to) in &edges {
            // every declaration the read may name hands on its ask: `ask` joins
            // them, so the outcome does not hang on the order of `uses`
            let from: Vec<String> = (uses.get(read).into_iter().flatten())
                .filter_map(|d| asks.get(d).cloned())
                .collect();
            for ann in &from {
                for d in to {
                    if decls.get(d).is_some_and(|a| admits(*a, ann)) && ask(asks, *d, ann.clone()) {
                        more = true;
                        grew = true;
                    }
                }
            }
        }
    }
    grew
}

/// Which store of a refused check asks for a widening.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Store {
    /// `null` / `undefined` stored into the receiver's own elements
    /// (`push` / `unshift`, `splice`'s items, `fill`'s value): only
    /// into arrays no annotation types.
    Elem,
    /// A `T[]` argument of a `(T | null)[]` parameter.
    Param,
}

/// The reads a refused check's `types` would take as `(T | null)[]`,
/// with the nullable element they take and how each is stored.
fn wants(ast: &Ast, types: &HashMap<ExprId, Type>) -> Vec<(ExprId, Type, Store)> {
    let mut out = Vec::new();
    for e in &ast.exprs {
        let Expr::Call { callee, args } = e else {
            continue;
        };
        match ast.get_expr(*callee) {
            Expr::Member { obj, name }
                if stores(name).is_some_and(|s| s.array_elems && s.in_place) =>
            {
                let Some(Type::Array(el)) = types.get(obj) else {
                    continue;
                };
                let nullish = |a: &ExprId| match types.get(a) {
                    Some(t @ (Type::Null | Type::Undefined)) => Nullish::of_type(t),
                    Some(Type::Nullable(t, n)) if **t == **el => Some(*n),
                    _ => None,
                };
                let written = &args[written_positions(ast, name, args)];
                if let Some(n) = written.iter().filter_map(nullish).reduce(Nullish::join) {
                    out.push((*obj, Type::Nullable(el.clone(), n), Store::Elem));
                }
            }
            _ => {
                let Some(Type::Function(params, _)) = types.get(callee) else {
                    continue;
                };
                for (a, p) in args.iter().zip(params) {
                    if let (Some(Type::Array(el)), Type::Array(pel)) = (types.get(a), p)
                        && matches!(&**pel, Type::Nullable(t, _) if **t == **el)
                    {
                        out.push((*a, (**pel).clone(), Store::Param));
                    }
                }
            }
        }
    }
    out.retain(|(_, wide, _)| {
        matches!(wide, Type::Nullable(el, _) if matches!(**el, Type::Number | Type::String | Type::Boolean))
    });
    out
}

/// The declarations holding the array `read` reads: its own, and every
/// one an alias edge joins to them in either direction.
pub(super) fn holders(
    read: ExprId,
    edges: &[(ExprId, Vec<ExprId>)],
    uses: &HashMap<ExprId, HashSet<ExprId>>,
) -> HashSet<ExprId> {
    let mut out: HashSet<ExprId> = uses.get(&read).into_iter().flatten().copied().collect();
    let mut more = true;
    while more {
        more = false;
        for (r, to) in edges {
            let from = uses.get(r).into_iter().flatten();
            let joined: Vec<ExprId> = from.copied().chain(to.iter().copied()).collect();
            if joined.iter().any(|d| out.contains(d)) {
                for d in joined {
                    more |= out.insert(d);
                }
            }
        }
    }
    out
}

/// The widenings that make a store of a refused check legal ([`Store`]),
/// each over every declaration holding the array, or none when one of
/// them may not take it. `types` are the refused round's.
pub(super) fn refused(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    asks: &mut HashMap<ExprId, String>,
) -> bool {
    let wants = wants(ast, types);
    if wants.is_empty() {
        return false;
    }
    let decls = decls(ast);
    let uses = scope::bindings(ast);
    let edges = alias_edges(ast, &decls, &uses);
    let mut grew = false;
    for (read, wide, store) in wants {
        let ann = crate::check_type_to_ann::type_to_value_ann(&Type::Array(Box::new(wide)));
        let held = holders(read, &edges, &uses);
        let takes = |d: &ExprId| match (decls.get(d), store) {
            (Some(None), _) => true,
            (Some(a), Store::Param) => admits(*a, &ann),
            _ => false,
        };
        if held.iter().all(takes) {
            for d in held {
                grew |= ask(asks, d, ann.clone());
            }
        }
    }
    grew
}

#[cfg(test)]
mod tests;
