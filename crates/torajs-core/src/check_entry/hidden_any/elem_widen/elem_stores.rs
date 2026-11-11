//! Array bindings an element store hands a value of another kind.
//!
//! `a[i] = v`, `a.push(v)`, `a.unshift(v)`, `a.splice(i, n, v)` and
//! `a.fill(v)`, each also borrowed (`Array.prototype.push.call(a, v)`),
//! store `v` into the array as is (§10.4.2.1, §23.1.3):
//! an `any` value stored into a `number[]` keeps its kind, and the
//! typed lane, which has no word for it, would convert it; one stored
//! into an array of an object shape or a class would be read back
//! through that shape's layout, whatever the value is. The check
//! admits such a store (an `any` value fits every type), so nothing
//! refuses it; each binding holding the array is annotated with the
//! element type that holds what it is given instead: `any[]` for an
//! `any` value, `__nullish(T)[]` for `null` (or `undefined` into a
//! lane that has no word for it) stored into an array of `number`,
//! `string` or `boolean` no annotation types (tsc reads a JS file
//! without strict null checks; into an annotated one it is a type
//! error). An array literal of `null` / `undefined` alone (`let f =
//! [undefined, undefined]`) carries no element type of its own (tsc
//! gives it `any[]` in a JS file): stores of `T` values of one scalar
//! kind widen it to `__nullish(T)[]`, stores of anything else to
//! `any[]`.
//!
//! The widened array must be built in the wider lane from the start:
//! every binding holding it ([`flow::holders`]) takes the wider
//! annotation, and each gets its array from an array literal or from
//! another of them. One that may hold an array made elsewhere (a
//! parameter, a call's result, a field) keeps its typed lane, as does
//! a store through anything but a binding's name, and so does an
//! array an array literal spreads ([`spread_reads`]).

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use super::{Stores, Widen, flow, is_scalar};
use crate::ast::{Ast, Expr, ExprId};
use crate::check::Type;
use calls::{Item, Items, Store, Uses};

/// The arrays an element store hands a value their lane has no word
/// for: (the read of the array, its element type, how far it widens).
fn wants(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    uses: &mut Uses<'_>,
) -> Vec<(ExprId, Type, Widen)> {
    let mut out = Vec::new();
    for e in &ast.exprs {
        let store = match e {
            Expr::Assign { target, value } => match ast.get_expr(*target) {
                Expr::Index { obj, .. } => Store::index(*obj, value),
                _ => continue,
            },
            Expr::Call { callee, args } => match calls::store_call(ast, *callee, args) {
                Some(s) => s,
                None => continue,
            },
            _ => continue,
        };
        let obj = store.recv;
        if !matches!(ast.get_expr(obj), Expr::Ident(_)) {
            continue;
        }
        let Some(Type::Array(el)) = types.get(&obj) else {
            continue;
        };
        let Some(values) = store.items(ast, uses) else {
            continue;
        };
        let (el, nullable) = match &**el {
            Type::Nullable(t, _) => ((**t).clone(), true),
            t => (t.clone(), false),
        };
        if matches!(el, Type::Null | Type::Undefined) {
            out.extend(nullish_alone(ast, types, values).map(|(el, w)| (obj, el, w)));
            continue;
        }
        let scalar = is_scalar(&el);
        if !scalar && !matches!(el, Type::Struct(_) | Type::ClassRef(_)) {
            continue;
        }
        let w = (values.iter())
            .filter_map(|v| match stored_type(ast, types, v).as_deref() {
                Some(Type::Any) => Some(Widen::Any),
                _ if nullable || !scalar => None,
                Some(Type::Undefined) if el == Type::Number => None,
                Some(Type::Null | Type::Undefined) => Some(Widen::Nullish),
                Some(Type::Nullable(t, _)) if **t == el => Some(Widen::Nullish),
                _ => None,
            })
            .max();
        if let Some(w) = w {
            out.push((obj, el, w));
        }
    }
    out
}

/// How a store of `values` widens an array literal of `null` /
/// `undefined` alone: not when each is nullish, to `__nullish(T)[]`
/// when every other one is a `T` of one scalar kind, else (a function,
/// an object: no `__nullish(T)[]` lane holds one) to `any[]`. A value
/// a refused check left untyped beside a typed one may be of any kind.
fn nullish_alone(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    values: Items<'_>,
) -> Option<(Type, Widen)> {
    let (mut kind, mut untyped) = (None, false);
    for v in values.iter() {
        let t = match stored_type(ast, types, v).map(Cow::into_owned) {
            Some(Type::Null | Type::Undefined) => continue,
            None => {
                untyped = true;
                continue;
            }
            Some(Type::Nullable(t, _)) => *t,
            Some(t) => t,
        };
        let t = match t {
            Type::Literal(l) => l.base(),
            t => t.lane(),
        };
        if !is_scalar(&t) || kind.as_ref().is_some_and(|k| *k != t) {
            return Some((Type::Any, Widen::Any));
        }
        kind = Some(t);
    }
    match kind {
        Some(_) if untyped => Some((Type::Any, Widen::Any)),
        k => k.map(|t| (t, Widen::Nullish)),
    }
}

/// The type of what `v` hands an element store: each element of a
/// spread (`a.push(...xs)`) or of an `apply` argument list, else the
/// value itself. A nullable array hands its elements (spreading or
/// applying `null` throws or hands nothing); an argument list of
/// another type than an array may hold values of any kind (§7.3.18
/// reads it as array-like).
fn stored_type<'t>(ast: &Ast, types: &'t HashMap<ExprId, Type>, v: Item) -> Option<Cow<'t, Type>> {
    let (list, spread) = match v {
        Item::Each(list) => (list, false),
        Item::Value(v) => match ast.get_expr(v) {
            Expr::Spread { expr } => (*expr, true),
            _ => return types.get(&v).map(Cow::Borrowed),
        },
    };
    let t = match types.get(&list)? {
        Type::Nullable(t, _) => &**t,
        t => t,
    };
    match t {
        Type::Array(el) => Some(Cow::Borrowed(&**el)),
        _ if spread && !matches!(t, Type::Any) => None,
        _ => Some(Cow::Owned(Type::Any)),
    }
}

/// Widen every binding holding an array an element store hands a
/// value its lane has no word for ([`wants`]), when each of them may
/// take the wider annotation and gets its array from an array literal
/// or another of them; true when one was new or widened further.
pub(super) fn extend(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    asks: &mut HashMap<ExprId, String>,
    stores: &Stores,
) -> bool {
    let mut uses = Uses::new(ast);
    let wants = wants(ast, types, &mut uses);
    if wants.is_empty() {
        return false;
    }
    let decls = flow::decls(ast);
    let uses = uses.into_map();
    let edges = flow::alias_edges(ast, &decls, &uses);
    let mut grew = false;
    for (read, el, w) in wants {
        let ann = match w {
            Widen::Any => "any[]".to_string(),
            Widen::Nullish => crate::check_type_to_ann::type_to_value_ann(&Type::Array(Box::new(
                Type::Nullable(Box::new(el), crate::check::Nullish::Both),
            ))),
        };
        let held = flow::holders(read, &edges, &uses);
        let takes = |d: &ExprId| match decls.get(d) {
            Some(None) => true,
            Some(a) => w == Widen::Any && flow::admits(*a, &ann),
            None => false,
        };
        if held.is_empty()
            || !stores.allows(&held)
            || !held.iter().all(takes)
            || !sourced(ast, &uses, &held)
            || spread_reads(ast, &uses, &held)
        {
            continue;
        }
        stores.widen(&held);
        for d in held {
            grew |= flow::ask(asks, d, ann.clone());
        }
    }
    grew
}

/// Whether every array the declarations `held` (by initializer) hold
/// comes from an array literal or from one of them: each initializer,
/// and each value a store by name hands one.
fn sourced(ast: &Ast, uses: &HashMap<ExprId, HashSet<ExprId>>, held: &HashSet<ExprId>) -> bool {
    let within = |v: &ExprId| match ast.get_expr(*v) {
        Expr::Array(_) => true,
        Expr::Ident(_) => uses.get(v).is_some_and(|d| d.is_subset(held)),
        _ => false,
    };
    if !held.iter().all(within) {
        return false;
    }
    ast.exprs.iter().all(|e| match e {
        Expr::Assign { target, value } => {
            let reaches = uses.get(target).is_some_and(|d| !d.is_disjoint(held));
            !reaches || within(value)
        }
        _ => true,
    })
}

/// Whether an array literal spreads the array one of `held` holds, or
/// an array the check types from it (`[...a]`, `[...a.slice()]`, a
/// spread of `const e = a.map(g)`). The literal is built in the lane
/// its own type names, and one typed by an annotation checks each
/// element against it, so spreading the widened array into it would
/// throw where the language copies the elements as they are.
fn spread_reads(
    ast: &Ast,
    uses: &HashMap<ExprId, HashSet<ExprId>>,
    held: &HashSet<ExprId>,
) -> bool {
    let from = derived(ast, uses, held);
    ast.exprs.iter().any(|e| {
        match e {
        Expr::Array(elems) => elems.iter().any(|x| {
            matches!(ast.get_expr(*x), Expr::Spread { expr } if reads_from(ast, uses, &from, *expr))
        }),
        _ => false,
    }
    })
}

/// `held`, and every declaration whose array the check types from one
/// of them: an initializer or a store by name that [`reads_from`] it.
fn derived(
    ast: &Ast,
    uses: &HashMap<ExprId, HashSet<ExprId>>,
    held: &HashSet<ExprId>,
) -> HashSet<ExprId> {
    let decls = flow::decls(ast);
    let mut from = held.clone();
    loop {
        let mut next: HashSet<ExprId> = (decls.keys())
            .filter(|d| !from.contains(*d) && reads_from(ast, uses, &from, **d))
            .copied()
            .collect();
        for e in &ast.exprs {
            if let Expr::Assign { target, value } = e
                && reads_from(ast, uses, &from, *value)
                && let Some(ds) = uses.get(target)
            {
                next.extend(ds.difference(&from));
            }
        }
        if next.is_empty() {
            return from;
        }
        from.extend(next);
    }
}

/// Whether `e` reads the array one of `from` holds by name, or calls a
/// method on such a read (`a.slice()`, `a.map(g)`, `a.concat()`), whose
/// result the check types from that array.
fn reads_from(
    ast: &Ast,
    uses: &HashMap<ExprId, HashSet<ExprId>>,
    from: &HashSet<ExprId>,
    e: ExprId,
) -> bool {
    match ast.get_expr(e) {
        Expr::Ident(_) => uses.get(&e).is_some_and(|d| !d.is_disjoint(from)),
        Expr::Call { callee, .. } => match ast.get_expr(*callee) {
            Expr::Member { obj, .. } => reads_from(ast, uses, from, *obj),
            _ => false,
        },
        Expr::As { expr, .. } => reads_from(ast, uses, from, *expr),
        _ => false,
    }
}

mod calls;

#[cfg(test)]
mod tests;
