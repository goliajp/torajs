//! Where the arrays a widening would retype come from, and whether an
//! array literal spreads one of them.

use std::collections::{HashMap, HashSet};

use super::flow;
use crate::ast::{Ast, Expr, ExprId};

/// Whether every array the declarations `held` (by initializer) hold
/// comes from an array literal or from one of them: each initializer,
/// and each value a store by name hands one.
pub(super) fn sourced(
    ast: &Ast,
    uses: &HashMap<ExprId, HashSet<ExprId>>,
    held: &HashSet<ExprId>,
) -> bool {
    let within = |v: &ExprId| match ast.get_expr(*v) {
        Expr::Array(_) => true,
        Expr::Ident(_) | Expr::UndefSlot(_) => uses.get(v).is_some_and(|d| d.is_subset(held)),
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
pub(super) fn spread_reads(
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
        Expr::Ident(_) | Expr::UndefSlot(_) => uses.get(&e).is_some_and(|d| !d.is_disjoint(from)),
        Expr::Call { callee, .. } => match ast.get_expr(*callee) {
            Expr::Member { obj, .. } => reads_from(ast, uses, from, *obj),
            _ => false,
        },
        Expr::As { expr, .. } => reads_from(ast, uses, from, *expr),
        _ => false,
    }
}
