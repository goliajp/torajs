//! Whether a pointer-shaped value may hold its slot's undefined cell,
//! read off the source as the checker sees it.
//!
//! The checker-side reading of the lowering's
//! `ssa_lower_nullable_guard::is_undefable_heap_source`, over the shapes
//! the source spells: an assertion out of `any` into a pointer-shaped
//! type, a binding initialized with one, a read past the end of an array
//! of such elements and its `find` / `pop` / `shift` / `at` exits, a
//! field read, an optional chain, and an operator that hands one of its
//! operands on.

use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check::{Checker, FnSlot, Type};
use crate::ssa_lower_nullable_guard::{passed_through, spells_undef_with_generic_cell};

/// How many bindings a read is followed through to an initializer.
const BINDING_HOPS: u32 = 8;

pub(super) fn may_hold_cell(checker: &Checker, ast: &Ast, eid: ExprId) -> bool {
    holds(checker, ast, eid, BINDING_HOPS)
}

fn holds(checker: &Checker, ast: &Ast, eid: ExprId, hops: u32) -> bool {
    let ty = |e: &ExprId| checker.expr_types.get(e);
    if matches!(ty(&eid), Some(Type::Nullable(..)))
        || (passed_through(ast, eid).into_iter().flatten()).any(|e| holds(checker, ast, e, hops))
    {
        return true;
    }
    let heap_elems = |obj: &ExprId| matches!(ty(obj), Some(Type::Array(elem)) if spells_undef_with_generic_cell(elem));
    match ast.get_expr(eid) {
        Expr::Ident(n) => {
            hops > 0
                && binding_init(checker, ast, n)
                    .is_some_and(|init| holds(checker, ast, init, hops - 1))
        }
        Expr::Index { obj, .. } | Expr::OptIndex { obj, .. } => heap_elems(obj),
        Expr::Call { callee, .. } => matches!(ast.get_expr(*callee),
            Expr::Member { obj, name }
            if matches!(name.as_str(), "find" | "findLast" | "pop" | "shift" | "at")
                && heap_elems(obj)),
        Expr::Member { .. } | Expr::OptChain { .. } => {
            ty(&eid).is_some_and(spells_undef_with_generic_cell)
        }
        Expr::As { expr, .. } => {
            (matches!(ty(expr), Some(Type::Any))
                && ty(&eid).is_some_and(spells_undef_with_generic_cell))
                || holds(checker, ast, *expr, hops)
        }
        _ => false,
    }
}

/// The initializer of the binding a read of `name` reaches: the nearest
/// one in scope, or a top-level declaration a function body reads as a
/// global.
fn binding_init(checker: &Checker, ast: &Ast, name: &str) -> Option<ExprId> {
    if let Some(info) = checker.lookup(name) {
        return match info.decl {
            Some(FnSlot::Let(init)) => Some(init),
            _ => None,
        };
    }
    crate::ast::toplevel_stmts_flat(ast)
        .into_iter()
        .map(|s| match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => inner.as_ref(),
            s => s,
        })
        .find_map(|s| match s {
            Stmt::LetDecl { name: n, init, .. } if n == name => Some(*init),
            _ => None,
        })
}
