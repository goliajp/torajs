//! `Array<T>.reduce(cb, seed)` / `.reduceRight(cb, seed)`
//! heterogeneous accumulator wedge — the method-table entry
//! declares the shape as `((T, T) => T, T) => T` and rejects
//! e.g. `[1,2,3].reduce((a: string, x: number) => a + x, '')`
//! even though it is legal TypeScript (spec §23.1.3.24 lets
//! the accumulator U differ from the element T when a seed of
//! type U is supplied).
//!
//! Accepts:
//! - cb `(U, T) => U` — accumulator = U, element = T
//! - cb `(any, T) => R` — Any-param widening (contravariance);
//!   result follows the cb's actual return
//!   for U ∈ {Number, String, Boolean, Any}, and an object U whose
//!   callback return is `Any` (the boxed accumulator lane). A seeded
//!   `Any` return or an `Any` seed answers the accumulator's U, an
//!   object or array one only
//!   ([`crate::check_type_of_call::reduce_acc::seeded_result`]).
//!   Homogeneous `(T, T) => T` stays with the method-table arm unless
//!   its return or its seed is `Any`; a Void-ret
//!   reduce keeps the sister [`arr_pred_void_cb`] Any-fold lane.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

pub(crate) fn try_match(
    checker: &mut Checker,
    ast: &Ast,
    callee: &ExprId,
    args: &[ExprId],
) -> Option<Result<Type, String>> {
    let Expr::Member {
        obj: src_id,
        name: m_name,
    } = ast.get_expr(*callee)
    else {
        return None;
    };
    if m_name != "reduce" && m_name != "reduceRight" {
        return None;
    }
    if args.is_empty() {
        return None;
    }
    let src_ty = match crate::check::receiver_type(checker, ast, *src_id) {
        Ok(t) => t,
        Err(_) => return None,
    };
    let Type::Array(elem) = &src_ty else {
        return None;
    };
    let cb_ty = match checker.type_of(ast, args[0]) {
        Ok(t) => t,
        Err(e) => return Some(Err(e)),
    };
    let Type::Function(ps, ret) = &cb_ty else {
        return None;
    };
    if ps.is_empty() || ps.len() > 4 {
        return None;
    }
    // Second cb param (when present) must be elem-typed or Any —
    // gate the receiver flow through as-is (contravariance).
    if ps.len() >= 2 && !ps[1].takes_members_of(elem) && ps[1] != Type::Any && **elem != Type::Any {
        return None;
    }
    // First cb param (the accumulator) types the result. Same-`T`
    // acc keeps the method-table arm unless an `any` return or seed
    // may hand a typed accumulator a value of another kind; only
    // primitive-U lanes we can round-trip through the run-time boxed
    // acc slot are admitted here.
    let acc_ty = &ps[0];
    let any_seed = args
        .get(1)
        .is_some_and(|&s| checker.type_of(ast, s).is_ok_and(|t| t == Type::Any));
    if acc_ty == elem.as_ref() && (*acc_ty == Type::Any || (**ret != Type::Any && !any_seed)) {
        return None;
    }
    // An object accumulator whose callback return the sniff could not
    // name (`(acc: Acc, x) => ({ hi: Math.max(acc.hi, x) })`) rides
    // the boxed slot too: the lane hands each boxed accumulator to the
    // callback's object parameter through its boxed entry.
    let boxed_struct = matches!(acc_ty, Type::Struct(_)) && **ret == Type::Any;
    if !boxed_struct
        && !matches!(
            acc_ty,
            Type::Number | Type::String | Type::Boolean | Type::Any
        )
    {
        return None;
    }
    // Void ret is the sister wedge's territory.
    if matches!(**ret, Type::Void) {
        return None;
    }
    // The seed (args[1]) should agree with acc — the runtime box
    // stores it as the acc slot's shape and a mismatch would
    // silent-mistype the very first fold.
    if let Some(&seed_id) = args.get(1) {
        let seed_ty = match checker.type_of(ast, seed_id) {
            Ok(t) => t,
            Err(e) => return Some(Err(e)),
        };
        if seed_ty != *acc_ty && !matches!(*acc_ty, Type::Any) && !matches!(seed_ty, Type::Any) {
            return Some(Err(format!(
                "Array<{elem:?}>.{m_name} seed is {seed_ty:?} but accumulator is {acc_ty:?}"
            )));
        }
    }
    // type_of + drop remaining args (thisArg lane).
    for &t in args.iter().skip(2) {
        if let Err(e) = checker.type_of(ast, t) {
            return Some(Err(e));
        }
    }
    if **ret == Type::Any || any_seed {
        return Some(crate::check_type_of_call::reduce_acc::seeded_result(
            checker, ast, acc_ty, ret, args,
        ));
    }
    Some(Ok((**ret).clone()))
}
