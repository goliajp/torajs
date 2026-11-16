//! `Stmt::Return(maybe_expr)` typecheck pulled out of
//! [`crate::check::Checker::check_stmt`]'s `Stmt::Return` arm as
//! chunk-99 of the check_stmt decomp.
//!
//! Rules preserved exactly:
//!
//! 1. **Outside fn** — `expected_return` is `None`: push error
//!    "return outside of a function".
//! 2. **Actual type** — bare `return` → `Type::Void`; `return expr`
//!    → `type_of(expr)`; type-of error propagated to errors list.
//! 3. **V3-18 Nullable<T> return wedge** — expected `Nullable<T>`
//!    accepts both `T`-typed and `Null` values (mirrors call-arg
//!    widening for params).
//! 4. **P0.9 assignability check** — return-type uses the
//!    assignability lattice so Any-typed expected (or structs
//!    containing Any fields) accept concrete returned values.
//!    Previous strict-eq blocked default-Any generators returning
//!    concrete iterator-result structs.
//! 5. **Move-out** — returning a non-Copy ident moves it out to the
//!    caller; borrowed aliases may escape (retain-at-return gives
//!    the caller its own +1).

use crate::ast::{Ast, ExprId, Stmt};
use crate::check::{Checker, DiagPush, Type};
use crate::check_assign_target::twin_field;
use crate::check_assignable::{hidden_any, is_assignable_to_resolved};
use crate::check_stmt_let_decl::held_any::face;
use crate::check_type_of_call_generic_ident::context::type_of_raw_in;

pub(crate) fn check(checker: &mut Checker, ast: &Ast, maybe_expr: Option<ExprId>) {
    let Some(expected) = checker.expected_return.clone() else {
        checker
            .errors
            .push_err("`return` outside of a function".into());
        return;
    };
    if let Some(eid) = maybe_expr {
        twin_field::bind_twin_call(checker, ast, &expected, eid);
    }
    let actual = match maybe_expr {
        None => Type::Void,
        Some(eid) => match type_of_raw_in(checker, ast, eid, &expected) {
            Ok(t) => t,
            Err(e) => {
                checker.errors.push_err(e);
                return;
            }
        },
    };
    if let Some(eid) = maybe_expr
        && let Some(msg) = adopts_pointer_lane(checker, ast, &expected, eid)
    {
        checker.errors.push_err(msg);
        return;
    }
    let actual = match maybe_expr {
        Some(eid) => {
            crate::check_assignable::in_declared_order(checker, ast, &expected, eid, actual)
        }
        None => actual,
    };
    let held = maybe_expr.and_then(|eid| face::refused(checker, ast, eid, &expected));
    let actual = held.unwrap_or(actual);
    if let Some(eid) = maybe_expr
        && (actual == Type::Any || actual != expected)
        && twin_field::asks_twin_ret(checker, ast, &expected, eid, &actual)
    {
        return;
    }
    let nullable_ok = if let Type::Nullable(inner, admits) = &expected {
        admits.fits(inner, &actual) == Some(true) || actual == **inner
    } else {
        false
    };
    let fits = || {
        is_assignable_to_resolved(
            &expected,
            &actual,
            &checker.class_structs,
            &checker.aliases,
            &checker.generic_alias_decls,
        )
    };
    let fits = nullable_ok
        || match maybe_expr {
            Some(eid) => crate::check_assignable::class_crossing::literal_scope(
                ast,
                crate::check_assignable::lit_pin::LitSite::Return,
                (eid, &actual),
                fits,
            ),
            None => fits(),
        };
    if !fits {
        checker.errors.push_err(format!(
            "return type mismatch: function expects {expected:?}, got {actual:?}"
        ));
    } else if let Some(eid) = maybe_expr
        && let Some(at) = hidden_any::escape_at(checker, ast, &expected, (eid, &actual), "return")
        && ret_written(checker, ast)
    {
        checker.errors.push_err(hidden_any::refusal(at));
        return;
    }
    if let Some(eid) = maybe_expr {
        crate::check::face_slots::record_return(checker, ast, &expected, eid, &actual);
    }
    if let Some(eid) = maybe_expr
        && !expected.is_copy()
    {
        checker.consume_escape(ast, eid);
    }
}

/// An async return of a nullable promise into a declared inner type
/// whose value travels as a pointer: the body's return slot holds
/// that pointer, and nothing converts the promise it would hand back
/// into it, so it is refused rather than settled with the promise.
/// An inner on the any lane is adopted when the result settles.
fn adopts_pointer_lane(
    checker: &Checker,
    ast: &Ast,
    expected: &Type,
    eid: ExprId,
) -> Option<String> {
    if !ast.async_ssa.return_calls.contains(&eid) {
        return None;
    }
    let crate::ast::Expr::Call { args, .. } = ast.get_expr(eid) else {
        return None;
    };
    let arg_ty = checker.expr_types.get(args.first()?)?;
    if !crate::check::awaited::promise_or_nullish(arg_ty) {
        return None;
    }
    let Type::Promise(inner) = expected else {
        return None;
    };
    let bare = match &**inner {
        Type::Nullable(v, _) => (**v).clone(),
        t => t.clone(),
    };
    if matches!(bare.lane(), Type::Number | Type::Boolean | Type::Any) {
        return None;
    }
    Some(format!(
        "not yet supported: an async function declared {expected:?} returning a nullable promise ({arg_ty:?})"
    ))
}

/// Did the program write the return type of the function being
/// checked? An inferred one is no slot the program typed.
fn ret_written(checker: &Checker, ast: &Ast) -> bool {
    let Some(owner) = checker.ret_owner.as_deref() else {
        return false;
    };
    ast.stmts.iter().any(|s| {
        matches!(s, Stmt::FnDecl { name, span, .. }
            if name == owner && ast.fn_ret_written(name, *span))
    })
}
