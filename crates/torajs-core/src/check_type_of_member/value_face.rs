//! The type of a class method read off its receiver, and of one with
//! defaults read as a value.
//!
//! A call through the receiver (`c.t()`) is a direct call of the
//! method's body, padded at the call site, so the body's signature
//! lists every parameter at its declared type and the direct call is
//! checked and lowered against exactly that. A read that hands the
//! method on as a value (`const m = c.t`, `[c.t]`) leaves no call for
//! the pad to reach: the value is the prototype's method cell, called
//! through its boxed entry, which binds each default on an `undefined`
//! argument (§10.2.11) and runs the receiver's own method (an
//! override's defaults, not the base's). Its type is the one
//! TypeScript gives it, a defaulted parameter being optional
//! (`(x?: number) => number`), so a call of the value may leave it out.

use crate::ast::{Ast, ExprId};
use crate::check::{Checker, Type};
use crate::check_type_of_member_accessor::class_name_of;

/// `recv.name` when `name` is a method of the receiver's class: the
/// method body's type with the implicit `__this` first param stripped
/// (the caller's args fill the rest), as [`value_face`] shows it.
/// Used by sibling-method calls left un-rewritten by desugar too.
///
/// RFC 20260715-nominal-class-identity — the class comes from the
/// receiver's NAME. This used to reverse-look-up "the first aliased
/// class with my struct shape", so `{a: 1}` could call
/// `class C { a; m() }`'s method and get its result.
pub(super) fn class_method(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    obj_ty: &Type,
    name: &str,
) -> Option<Type> {
    let cname = class_name_of(obj_ty, ast)?;
    let cm_name = format!("__cm_{cname}__{name}");
    let Some(Type::Function(params, ret)) = checker.globals.get(&cm_name) else {
        return None;
    };
    // the knife-4a `__torajs_argv` synthetic follows `__this` when the
    // body took the runtime argv face (the adapter feeds it; a caller
    // never spells it); since S1-T2 the argc rides the hidden sig slot
    let skip = 1 + usize::from(ast.method_argv_fns.contains(&cm_name));
    let (user_params, ret) = (params.get(skip..)?.to_vec(), ret.clone());
    let user_params = value_face(checker, ast, eid, &cm_name, skip, user_params);
    Some(Type::Function(user_params, ret))
}

/// `params` (the method body `fn_name`'s parameter types from position
/// `skip` on) as the read `eid` shows them: each defaulted one whose
/// default a call of the value runs optional, unless the read is a
/// call's callee or the body is a constructor's.
fn value_face(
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
    let bound: Vec<bool> = (defaults.iter().skip(skip))
        .map(|d| d.is_some_and(|d| value_call_binds(ast, fn_name, d)))
        .collect();
    if fn_name.ends_with("__ctor") || checker.held_any.is_callee(ast, eid) {
        return params;
    }
    params
        .into_iter()
        .enumerate()
        .map(|(i, t)| match t {
            Type::Any | Type::Nullable(_, _) | Type::Rest(_) => t,
            t if !bound.get(i).copied().unwrap_or(false) => t,
            // the call of the value pads an omitted argument with
            // `undefined`, which a `number` / `boolean` slot spells as
            // its own optional and any other slot only as `any`; the
            // value is an `any` cell either way, so its lowering is
            // the same
            t @ (Type::Number | Type::Boolean) => {
                Type::Nullable(Box::new(t), crate::check::Nullish::Undefined)
            }
            _ => Type::Any,
        })
        .collect()
}

/// Does a call of the method's value bind the default `d` on an
/// `undefined` argument? The adapter substitutes a literal itself;
/// any other default only the all-`any` twin runs, and a method may
/// have none (a `super` call in its body), or keep a default that
/// reads `arguments` off it.
fn value_call_binds(ast: &Ast, fn_name: &str, d: ExprId) -> bool {
    crate::ssa_lower_boxed_entry::DfltLit::of_default(ast, d).is_some()
        || crate::ast::is_absent_default(ast, d)
        || ast.cmany_twins.contains_key(fn_name) && crate::ast::twin_runs_default(ast, d)
}
