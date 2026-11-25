//! The handler half of the receiver reading: whether a handler takes
//! its value on a typed lane, the source annotation read lazily, and
//! the value a `.then` / `.catch` call settles with from its handlers.

use super::super::{Ast, ExprId, Stmt, infer_return_ann};
use super::{Leg, PromiseTables, handler_ret_ann, join_legs, resolve_promise_inner_ann};
use crate::ast::type_ann::kw;
use crate::check_type_of_call_promise_then::is_reject_mint;

/// The value a `.then(..)` / `.catch(..)` call `eid` on `obj` settles
/// with.
pub(super) fn then_catch_inner(
    ast: &Ast,
    (eid, obj): (ExprId, ExprId),
    (name, args): (&str, &[ExprId]),
    t: &PromiseTables<'_>,
) -> Option<String> {
    let src = || resolve_promise_inner_ann(ast, obj, t);
    let ok_leg = |cb| handler_ret_ann(ast, (eid, cb), Leg::Fulfil, src, t);
    let err_leg = |cb| handler_ret_ann(ast, (eid, cb), Leg::Reject, src, t);
    match (name, args) {
        // §27.2.5.4: the derived promise settles from whichever
        // handler runs, so its value is either handler's return;
        // `.catch(onErr)` passes a fulfilled source's value through
        ("then", [on_ok, on_err, ..]) => join_legs(&ok_leg(*on_ok)?, &err_leg(*on_err)?),
        ("catch", [on_err, ..]) => {
            let pass = if is_reject_mint(ast, obj) {
                kw::never()
            } else {
                src()?
            };
            join_legs(&pass, &err_leg(*on_err)?)
        }
        (_, [on_ok, ..]) => ok_leg(*on_ok),
        _ => None,
    }
}

/// Does the function `name` take its first user parameter on a typed
/// lane: an annotation written on it, other than `any`, `unknown`, a
/// union or a nullable (which take every value on the any lane)?
pub(super) fn typed_lane_handler(ast: &Ast, name: &str) -> bool {
    let Some(params) = ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl {
            name: n, params, ..
        } if n == name => Some(params),
        _ => None,
    }) else {
        return false;
    };
    let user = params.iter().find(|p| p.name != "__env");
    user.and_then(|p| p.type_ann.as_deref()).is_some_and(|a| {
        !crate::ast::type_ann::kw::is_any_or_unknown(a)
            && !a.contains('|')
            && !crate::ast::type_ann::nullish::is_nullish_marker(a)
    })
}

/// The source's value annotation, read at most once.
pub(super) enum Lazy<F> {
    Ready(Option<String>),
    Later(F),
}

impl<F: FnOnce() -> Option<String>> Lazy<F> {
    pub(super) fn get(self) -> Option<String> {
        match self {
            Lazy::Ready(s) => s,
            Lazy::Later(f) => f(),
        }
    }
}

/// Rerun the return-ann sniff for a lifted closure body with the
/// first user param seeded to `param_inner_ann` — used when the
/// up-front sniff failed only because the param carried no ann.
pub(super) fn sniff_body_with_param_seed(
    ast: &Ast,
    fn_name: &str,
    param_inner_ann: &str,
) -> Option<String> {
    for s in &ast.stmts {
        if let Stmt::FnDecl {
            name, params, body, ..
        } = s
            && name == fn_name
        {
            let mut synth = params.clone();
            let user_start = if synth.first().is_some_and(|p| p.name == "__env") {
                1
            } else {
                0
            };
            if let Some(p) = synth.get_mut(user_start)
                && p.type_ann.is_none()
            {
                p.type_ann = Some(param_inner_ann.to_string());
            }
            return infer_return_ann(&ast.exprs, body, &synth, &std::collections::HashMap::new());
        }
    }
    None
}
