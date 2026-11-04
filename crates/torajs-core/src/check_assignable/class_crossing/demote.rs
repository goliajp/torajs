//! A name-based method rewrite (`__cm_<C>__m(recv, …)`,
//! `__dispatch_m(recv, …)`) runs a method body of the receiver's class
//! chain. A receiver of class type `N` may hold an instance of a class
//! admitted into `N` that reads `m` from no such body (a field, an
//! accessor, `Object.prototype`): the call keeps its member shape there
//! (`cm_demote`), and the lowering finds the instance's own member.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::{NOTES, TABLE, chain, class_of};
use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

/// Every class whose instances a receiver of class `cname` may hold:
/// its own and its descendants, and, for each crossing into one of
/// those, the source class's own, transitively.
pub(crate) fn held(
    parents: &HashMap<String, Option<String>>,
    crossings: &BTreeMap<String, BTreeSet<String>>,
    cname: &str,
) -> BTreeSet<String> {
    let at_or_below = |x: &str, c: &str| chain(parents, c).any(|a| a == x);
    let mut held = BTreeSet::new();
    let mut work = vec![cname.to_string()];
    while let Some(x) = work.pop() {
        if !held.insert(x.clone()) {
            continue;
        }
        let below = parents.keys().filter(|c| at_or_below(&x, c));
        work.extend(below.cloned());
        for (to, from) in crossings {
            if at_or_below(&x, to) {
                work.extend(from.iter().cloned());
            }
        }
    }
    held
}

/// The crossings noted so far this round.
pub(crate) fn noted() -> BTreeMap<String, BTreeSet<String>> {
    NOTES.with(|n| n.borrow().crossings.clone())
}

/// How many crossings were noted so far this round.
pub(crate) fn noted_size() -> usize {
    NOTES.with(|n| n.borrow().crossings.values().map(BTreeSet::len).sum())
}

/// Whether a receiver typed `recv` may hold an instance whose class
/// chain declares no method `m`.
pub(crate) fn misses_body(recv: &Type, m: &str) -> bool {
    let Some(n) = class_of(recv) else {
        return false;
    };
    NOTES.with(|notes| {
        let notes = notes.borrow();
        if notes.crossings.is_empty() {
            return false;
        }
        let table = TABLE.with(|t| t.borrow().clone());
        let declares = |c: &str| table.methods.get(c).is_some_and(|ms| ms.contains(m));
        (held(&table.parents, &notes.crossings, n).iter())
            .any(|h| !chain(&table.parents, h).any(declares))
    })
}

/// The method name of the original member call `alt` of a rewrite.
pub(crate) fn alt_method(ast: &Ast, alt: ExprId) -> Option<&str> {
    let Expr::Call { callee, .. } = ast.get_expr(alt) else {
        return None;
    };
    let mut e = *callee;
    while let Expr::As { expr, .. } = ast.get_expr(e) {
        e = *expr;
    }
    match ast.get_expr(e) {
        Expr::Member { name, .. } => Some(name),
        _ => None,
    }
}

/// Whether a run left a rewrite standing that the crossings it noted
/// (after the call was typed) say keeps its member shape: the next run
/// reads them from the call on.
pub(crate) fn stale(ast: &Ast, c: &Checker) -> bool {
    if NOTES.with(|n| n.borrow().crossings.is_empty()) {
        return false;
    }
    (ast.speculative_cm_rewrites.iter())
        .filter(|(call, _)| !c.demoted_cm_rewrites.contains_key(call))
        .any(|(call, alt)| {
            let Expr::Call { args, .. } = ast.get_expr(*call) else {
                return false;
            };
            let recv = args.first().and_then(|a| c.expr_types.get(a));
            let m = alt_method(ast, *alt);
            recv.zip(m).is_some_and(|(t, m)| misses_body(t, m))
        })
}
