//! The scalar params that keep the caller-side coerce for an `any`
//! argument, where every other param of a clonable callee takes the
//! any-widen clone.

use crate::ast::Ast;
use crate::check::Type;

/// Whether param `i` of `callee`, typed `param_ty`, keeps the
/// caller-side coerce for an `any` argument.
///
/// A `string` / `number` / `boolean` param with a default: the
/// caller-side lane substitutes the default for a run-time `undefined`,
/// and the widened clone would not.
///
/// A `number` / `boolean` param of a class's `__new_` factory: every
/// class has an any-receiver twin of each method whose arguments are
/// `any`, and a method that builds an instance of its class
/// (`new Vec2(this.x * k, …)`) calls the factory with them from that
/// twin. A clone reached from there linked the dynamic runtime into a
/// program that never boxes an instance. Only the factory is kept: a
/// lifted arrow (`__closure_N`), a nested function (`__nested_…`) or a
/// user's own `__x` binds the value as passed like any other function.
///
/// A `number` / `boolean` param of a generator's desugared factory: its
/// clone, reached from another generator's step body, stored the box
/// itself into the `number` field of the step class it shares with the
/// original.
pub(super) fn keeps_scalar_coerce(ast: &Ast, callee: &str, i: usize, param_ty: &Type) -> bool {
    match param_ty {
        Type::String => super::param_has_default(ast, callee, i),
        Type::Number | Type::Boolean => {
            super::param_has_default(ast, callee, i)
                || callee.starts_with("__new_")
                || ast.generator_factory_classes.contains_key(callee)
        }
        _ => false,
    }
}
