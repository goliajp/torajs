//! Which returns of a function value of another face the return census
//! can serve. A call reads the census by the body its callee names
//! (`super::ret_bodies`): a function by its name, an instance method by
//! the bodies its receiver's class resolves, a `const` closure by the
//! binding. A getter is read, not called, a closure handed on as a
//! value has no name a call spells, and a promise's value reaches its
//! reader through the job queue: none of those reads asks the census.

use crate::ast::{Ast, Expr, Stmt};
use crate::check::{Checker, DiagPush, Type};

/// `return value` (typed `value_ty`, its face `held`) from a function
/// declared to return `ret_ty`: is it a `F | undefined` handed to a
/// `G | undefined` of another face that no call of the function can
/// find in the census? Such a pair is admitted only for the census to
/// route, so the return keeps the refusal it had without one, and the
/// answer says it was refused.
pub(super) fn refuse_unreached(
    checker: &mut Checker,
    ast: &Ast,
    (ret_ty, value_ty): (&Type, &Type),
    held: &Type,
) -> bool {
    let refused = unreached(checker, ast, (ret_ty, value_ty), held);
    if refused {
        checker.errors.push_err(format!(
            "return type mismatch: function expects {ret_ty:?}, got {value_ty:?}"
        ));
    }
    refused
}

fn unreached(
    checker: &Checker,
    ast: &Ast,
    (ret_ty, value_ty): (&Type, &Type),
    held: &Type,
) -> bool {
    let (slot, value, settled) = match (ret_ty, value_ty) {
        (Type::Promise(s), Type::Promise(v)) => (s.as_ref(), v.as_ref(), true),
        _ => (ret_ty, value_ty, false),
    };
    let both_nullable =
        matches!(slot, Type::Nullable(_, _)) && matches!(value, Type::Nullable(_, _));
    if !both_nullable || slot == value || super::nullable_fn_pair(value, slot).is_none() {
        return false;
    }
    let held = if settled { value } else { held };
    if !super::faces_differ(held, slot) {
        return false;
    }
    settled
        || checker
            .ret_owner
            .as_deref()
            .is_none_or(|owner| !owner_reached(ast, owner))
}

/// Does a call name the body `owner` the way the census reads it?
fn owner_reached(ast: &Ast, owner: &str) -> bool {
    if owner.starts_with("__sm_") {
        return false;
    }
    if named_as_value(ast, owner) {
        return false;
    }
    let getters = crate::ast::accessor_lookup::getter_fns_by_prop(ast);
    if getters.values().flatten().any(|g| *g == owner) {
        return false;
    }
    let is_closure = ast
        .exprs
        .iter()
        .any(|e| matches!(e, Expr::Closure { fn_name, .. } if fn_name == owner));
    !is_closure || const_holds(ast, &ast.stmts, owner)
}

/// Is `owner` named anywhere but as a callee (`const h = get`,
/// `[get].map(...)`)? A call through such a value names the binding it
/// went to, not `owner`, so it does not read the census.
fn named_as_value(ast: &Ast, owner: &str) -> bool {
    let is_owner = |e: crate::ast::ExprId| matches!(ast.get_expr(e), Expr::Ident(n) if n == owner);
    let named = ast
        .exprs
        .iter()
        .filter(|e| matches!(e, Expr::Ident(n) if n == owner))
        .count();
    let called = (ast.exprs.iter())
        .filter(|e| matches!(e, Expr::Call { callee, .. } if is_owner(*callee)))
        .count();
    named > called
}

/// Is closure `owner` the initializer of an unannotated `const`, which
/// a call reaches by the binding's name?
fn const_holds(ast: &Ast, stmts: &[Stmt], owner: &str) -> bool {
    stmts.iter().any(|s| {
        let here = matches!(s, Stmt::LetDecl { type_ann: None, mutable: false, init, .. }
            if matches!(ast.get_expr(*init), Expr::Closure { fn_name, .. } if fn_name == owner));
        let mut nested = false;
        crate::ast::stmt_nested_lists::for_each_nested_list(s, &mut |inner| {
            nested |= const_holds(ast, inner, owner)
        });
        here || nested
    })
}

#[cfg(test)]
mod tests;
