//! `x++` / `--x`: the update expression's target and answer. Moved
//! out of [`crate::check_type_of_misc`].

use crate::ast::{Ast, ExprId};
use crate::check::{Checker, Type};

pub(crate) fn check_post_incr(
    checker: &mut Checker,
    ast: &Ast,
    target: ExprId,
) -> Result<Type, String> {
    // G2.5 — `globalThis.x++` is a member store in update-expression
    // clothing; same builtin-name gate as the assign / delete arms.
    match ast.get_expr(target) {
        crate::ast::Expr::Member { obj, name } => {
            crate::check_type_of_assign::reject_globalthis_mutation(
                checker,
                ast,
                *obj,
                Some(name.as_str()),
            )?;
            // RFC 20260915 #8 — a lifted `const` / `using` field.
            crate::check_assign_target::reject_const_lifted_update(checker, ast, target)?;
        }
        crate::ast::Expr::Index { obj, index } => {
            crate::check_type_of_assign::reject_globalthis_mutation(
                checker,
                ast,
                *obj,
                crate::check_type_of_assign::literal_index_key(ast, *index),
            )?;
        }
        _ => {}
    }
    let ty = checker.type_of(ast, target)?;
    // a bigint `const` stepped where it is declared has no lane yet
    // (§9.1.1.1.5 throws once the step is stored back); a write from a
    // nested function is rewritten to that throw before the checker runs
    if ty == Type::BigInt
        && let crate::ast::Expr::Ident(n) = ast.get_expr(target)
        && checker.lookup(n).is_some_and(|i| !i.mutable)
    {
        return Err("post-increment requires a number target, got BigInt".to_string());
    }
    // RFC 20260730-undeclared-ident, write position — §13.4.4.1 step 1
    // is GetValue on the target, so an update expression over an
    // unresolvable name raises the READ-side ReferenceError before any
    // write happens. The type_of above marked the target; keep the mark
    // (the post-incr lowering lane consults it by target eid and emits
    // the throw) and answer Any — the value lane past the throw is
    // unreachable.
    if checker.undeclared_reads.contains_key(&target) {
        return Ok(Type::Any);
    }
    // ES §13.4.4.1 step 1 is ToNumeric, so an update expression is
    // legal over any value — `"5"++` is 6, `true++` is 2. The typed
    // lane still demands a Number because it adds one at the slot's
    // own width with no coercion in between; an `any` slot carries
    // the coercion into the runtime step and answers `any` (the
    // result is a Number or, for a BigInt operand, a BigInt).
    // A `bigint` name steps as a BigInt (ToNumeric hands it back as it
    // is); a bigint property or element has no lane yet.
    match ty {
        Type::Number => Ok(Type::Number),
        Type::Any => Ok(Type::Any),
        Type::BigInt if matches!(ast.get_expr(target), crate::ast::Expr::Ident(_)) => {
            Ok(Type::BigInt)
        }
        other => Err(format!(
            "post-increment requires a number target, got {other:?}"
        )),
    }
}
