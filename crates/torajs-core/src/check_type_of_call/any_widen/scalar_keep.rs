//! The scalar params that keep the caller-side coerce for an `any`
//! argument, where every other param of a clonable callee takes the
//! any-widen clone.

use crate::ast::{Ast, ExprId};
use crate::check::Type;

/// Whether param `i` of `callee`, typed `param_ty`, keeps the
/// caller-side coerce for an `any` argument.
///
/// A `string` / `number` / `boolean` / `bigint` param whose default is
/// not a literal ([`super::param_expr_default`]).
///
/// A `number` / `boolean` / `bigint` param of a class's `__new_`
/// factory called at `site` inside an any-receiver twin body
/// (`ast.twin_body_exprs`: a `__cmany_` / `__smany_` twin, and an arrow
/// lifted or a body cloned out of one, which keep the twin's nodes): a
/// method's twin takes every argument `any`, and a method that builds
/// an instance of its class (`new Vec2(this.x * k, …)`) calls the
/// factory with them from that twin. A clone reached from there linked
/// the dynamic runtime into a program that never boxes an instance. A
/// `new C(v)` the program writes elsewhere binds the value as passed.
/// Only a declared class's factory is kept: a lifted arrow
/// (`__closure_N`), a nested function (`__nested_…`) or a user's own
/// `__x`, `__new_x` included, binds the value as passed like any other
/// function.
///
/// A generator's desugared factory takes its all-`any` twin instead of
/// a clone; one that has no twin (`generator_any_twin_barred`) keeps the
/// coerce, since a clone of the factory would store the box itself into
/// the typed field of the iterator class it shares with the original.
pub(super) fn keeps_scalar_coerce(
    ast: &Ast,
    site: ExprId,
    callee: &str,
    i: usize,
    param_ty: &Type,
) -> bool {
    match param_ty {
        Type::String => super::param_expr_default(ast, callee, i),
        Type::Number | Type::Boolean | Type::BigInt => {
            super::param_expr_default(ast, callee, i)
                || (ast.twin_body_exprs.contains(&site) && class_factory(ast, callee))
                || crate::ast::desugar_generators_any_twin::generator_any_twin_barred(ast, callee)
        }
        _ => false,
    }
}

/// Is `callee` the factory `desugar_classes` wrote for a declared class?
fn class_factory(ast: &Ast, callee: &str) -> bool {
    callee
        .strip_prefix("__new_")
        .is_some_and(|c| ast.class_parents.contains_key(c))
}
