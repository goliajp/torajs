//! The `Promise<Array<U>>.then(cb)` / `.catch(cb)` arm.

use super::promise_of;
use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

/// P10.2-A4 (resumed-session 2026-05-22) —
/// `Promise<Array<U>>.then(cb)` / `.catch(cb)`. The
/// Promise.all<T>(promises) result has inner T=Array<U>,
/// which the generic .then/.catch arm above rejects
/// (it limits inner T to the i64-roundtrippable
/// Number/String/Boolean primitives).
///
/// cb sig is `(arr: Array<U>) => V` per spec (1-arg
/// structural sig accepted; mirrors A1.1's 0-arg arm
/// pattern for Promise<Undefined>). SystemV `int64_t
/// (*)(int64_t)` already passes Array ptr in rdi; cb
/// reads it directly. No runtime change.
///
/// cb return V: Void / Undefined / a throw-only body →
/// Promise<Undefined>; anything else → Promise<V> (a heap
/// V rides the kernel's REPR_HEAP return, as it does for
/// the any-parameter handlers).
///
/// cb does NOT retain the array past invocation —
/// source Promise still owns the Array ref for its
/// lifetime; the cb only reads through the passed
/// ptr. So no rc concern in either direction.
pub(super) fn try_then_array(
    checker: &mut Checker,
    ast: &Ast,
    callee: &ExprId,
    args: &[ExprId],
) -> Option<Result<Type, String>> {
    if let Expr::Member {
        obj: src_id,
        name: m_name,
    } = ast.get_expr(*callee)
        && (m_name == "then" || m_name == "catch")
        && args.len() == 1
    {
        let src_ty = match crate::check::receiver_type(checker, ast, *src_id) {
            Ok(t) => t,
            Err(e) => return Some(Err(e)),
        };
        if let Type::Promise(inner) = &src_ty
            && matches!(**inner, Type::Array(_))
        {
            let inner_arr_ty = (**inner).clone();
            let cb_ty = match checker.type_of(ast, args[0]) {
                Ok(t) => t,
                Err(e) => return Some(Err(e)),
            };
            /* `(v: any) => R`
             * over the Array-inner lane too (the combinator-result
             * shape: `Promise.allSettled(...).then((r: any) => ...)`).
             * Same knife-2 admit: the lowering marks PARAM_ANY off
             * the SSA sig and the kernel boxes per the source's
             * REPR_HEAP stamp; result is Promise<R>. */
            if let Type::Function(params, ret) = &cb_ty
                && params.len() == 1
                && matches!(params[0], Type::Any)
            {
                return Some(Ok(promise_of(ret)));
            }
            // A 0-arg handler ignores its argument slot — the same
            // admit the scalar-inner lane has carried since
            // P10.2-A1.1 (the kernels call through
            // `int64_t (*)(int64_t)` either way). Only the Array-
            // inner lane still refused: `Promise.all([…]).then(() =>
            // done())` was "cb must be `(arr: …) => V`, got
            // Function([], Void)" (test262 allSettled/resolved-immed
            // and three siblings; two of this rotation's own fixtures
            // had to spell `(_: any) =>` around it).
            if let Type::Function(params, ret) = &cb_ty
                && params.is_empty()
            {
                let result_inner = match &**ret {
                    Type::Void | Type::Never => Type::Undefined,
                    other => other.clone(),
                };
                return Some(Ok(promise_of(&result_inner)));
            }
            if let Type::Function(params, ret) = &cb_ty
                && params.len() == 1
                && params[0] == inner_arr_ty
            {
                let result_inner = match &**ret {
                    Type::Void | Type::Never | Type::Undefined => Type::Undefined,
                    other => other.clone(),
                };
                return Some(Ok(promise_of(&result_inner)));
            }
            return Some(Err(format!(
                "Promise.{m_name} on Promise<{inner_arr_ty:?}>: cb must be `(arr: {inner_arr_ty:?}) => V`, got {cb_ty:?}"
            )));
        }
    }
    None
}
