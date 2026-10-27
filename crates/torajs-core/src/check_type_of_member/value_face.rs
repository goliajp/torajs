//! The type of a class method with defaults read as a value.
//!
//! A call through the receiver (`c.t()`) is a direct call of the
//! method's body, padded at the call site, so the body's signature
//! lists every parameter at its declared type and the direct call is
//! checked and lowered against exactly that. A read that hands the
//! method on as a value (`const m = c.t`, `[c.t]`) leaves no call for
//! the pad to reach: the value is the prototype's method cell, called
//! through its boxed entry, which binds each default on an `undefined`
//! argument itself (§10.2.11) and runs the receiver's own method
//! (an override's defaults, not the base's). Its type is the one
//! TypeScript gives it, a defaulted parameter being optional
//! (`(x?: number) => number`), so a call of the value may leave it out.

use crate::ast::{Ast, ExprId};
use crate::check::{Checker, Type};

/// `params` (the method body `fn_name`'s parameter types from position
/// `skip` on) as the read `eid` shows them: each defaulted one optional,
/// unless the read is a call's callee or the body is a constructor's.
pub(super) fn value_face(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    fn_name: &str,
    skip: usize,
    params: Vec<Type>,
) -> Vec<Type> {
    let Some(defaults) = checker.fn_defaults.get(fn_name) else {
        return params;
    };
    let defaulted: Vec<bool> = defaults.iter().skip(skip).map(Option::is_some).collect();
    if fn_name.ends_with("__ctor") || checker.held_any.is_callee(ast, eid) {
        return params;
    }
    params
        .into_iter()
        .enumerate()
        .map(|(i, t)| match t {
            Type::Any | Type::Nullable(_) | Type::Rest(_) => t,
            t if !defaulted.get(i).copied().unwrap_or(false) => t,
            // the call of the value pads an omitted argument with
            // `undefined`, which a `number` / `boolean` slot spells as
            // its own optional and any other slot only as `any`; the
            // value is an `any` cell either way, so its lowering is
            // the same
            t @ (Type::Number | Type::Boolean) => Type::Nullable(Box::new(t)),
            _ => Type::Any,
        })
        .collect()
}
