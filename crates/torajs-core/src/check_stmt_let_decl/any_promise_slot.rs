//! A `Promise<T>` binding initialized with a promise of `any`.
//!
//! `const p: Promise<number> = Promise.resolve(x)` with `x: any` holding
//! `"s"` is a legal program whose annotation has no runtime meaning:
//! §27.2.4.7 settles the promise with `x` as it is, so `await p` is the
//! string. The settled value is not known statically, and code after an
//! `await` has no `any` version to fall back to at run time, so the
//! binding takes the face its initializer has: `Promise<any>`, whose
//! awaits and handlers read the value on the any lanes. The promise slot
//! holds every promise alike, so the lowering keeps it.
//!
//! The mark is the cross-type widen set (`crate::let_widen`), keyed by
//! the initializer, as for the scalar annotations
//! (`super::any_scalar_slot`).

use std::collections::HashMap;

use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId};
use crate::ast_desugar_builtin_new::promise::context::promise_inner;
use crate::check::Type as T;
use crate::check_type_of_call_promise_then::{is_reject_mint, typed_lane};

/// Whether a binding annotated `ann` joins the widen set keyed by `init`:
/// a scalar annotation over a read of an `any` value holds the box
/// (`super::any_scalar_slot`), a promise annotation takes [`takes_any`].
pub(crate) fn widens(ann: &str, init: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> bool {
    super::any_scalar_slot::takes_box(ann, init, ast, types) || takes_any(ann, init, ast, types)
}

/// Whether a binding annotated `ann` takes the face of `init`: the
/// annotation names a `Promise<T>` with a `T` other than `any`, and the
/// initializer types `Promise<any>` because it settles a value of any
/// kind. A `Promise.reject(r)` types `Promise<any>` too, as the `never`
/// a rejected promise fulfils with: the annotation names it truly.
fn takes_any(ann: &str, init: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> bool {
    promise_inner(ann).is_some_and(|i| !kw::is_any(&i))
        && untyped_init(init, ast, types)
        && !is_reject_mint(ast, init)
}

/// A promise whose settled value is unknown.
fn untyped(t: &T) -> bool {
    matches!(t, T::Promise(inner) if **inner == T::Any)
}

/// Whether `init` hands over a promise whose settled value is unknown:
/// one typed `Promise<any>`, a value typed `any` (a call answering
/// `any`, a read of one), or such a value asserted to a promise type,
/// which converts nothing. The settled value's layout is the writer's,
/// not the annotation's.
fn untyped_init(init: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> bool {
    let inner = match ast.get_expr(init) {
        Expr::As { expr, .. } => *expr,
        _ => init,
    };
    types.get(&init).is_some_and(untyped) || types.get(&inner) == Some(&T::Any)
}

/// The checker type of a binding annotated `ann` whose initializer is
/// in the widen set (`widened`): the initializer's `Promise<any>`. An
/// annotation whose `T` takes every value on the any lane (a union, a
/// nullable) reads the settled value as it is already, and keeps its
/// type.
pub(crate) fn checker_face(
    ann: &T,
    (init, ast): (ExprId, &Ast),
    types: &HashMap<ExprId, T>,
    widened: bool,
) -> Option<T> {
    (widened && matches!(ann, T::Promise(i) if typed_lane(i)) && untyped_init(init, ast, types))
        .then(|| T::Promise(Box::new(T::Any)))
}

/// Whether a promise binding annotated `ann` holds the box `init` hands
/// it (`super::held_any::family`): its initializer reads or answers an
/// `any` value (`read`), or a later assignment stores one (`widened`,
/// apart from the mark [`takes_any`] adds). An initializer that can
/// only make a promise keeps the promise slot and the `Promise<any>`
/// face, whatever the checker typed it.
pub(crate) fn holds(
    ann: Option<&str>,
    init: ExprId,
    (ast, types): (&Ast, &HashMap<ExprId, T>),
    (read, widened): (bool, bool),
) -> bool {
    let faced = ann.is_some_and(|a| takes_any(a, init, ast, types));
    !makes_promise(init, ast) && (read || (widened && !faced))
}

/// Whether `init` can only produce a promise: `new Promise(executor)`,
/// which the desugar made a call of an executor helper, or the
/// `promise` of `Promise.withResolvers()` (§27.2.4.8).
pub(super) fn makes_promise(init: ExprId, ast: &Ast) -> bool {
    use crate::ast_desugar_builtin_new::promise::context::executor_helper;
    match ast.get_expr(init) {
        Expr::Call { callee, .. } => {
            matches!(ast.get_expr(*callee), Expr::Ident(n) if executor_helper(n).is_some())
        }
        Expr::Member { obj, name } if name == "promise" => match ast.get_expr(*obj) {
            Expr::Call { callee, .. } => matches!(
                ast.get_expr(*callee),
                Expr::Member { obj: ns, name: m } if m == "withResolvers"
                    && matches!(ast.get_expr(*ns), Expr::Ident(p) if p == "Promise")
            ),
            _ => false,
        },
        _ => false,
    }
}
