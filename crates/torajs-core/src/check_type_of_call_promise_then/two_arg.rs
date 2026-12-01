//! The two-handler `Promise<T>.then(onOk, onRejected)` arm.

use super::{promise_of, twin_lane, two_leg_result};
use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

/// T-19.l (v0.5.0) — `Promise<T>.then(onOk, onRejected)`
/// 2-arg form. Spec equivalent of `.then(onOk).catch
/// (onRejected)`. Both cbs share the simple cb shape
/// `(v: T) => T`. Routed here BEFORE the regular method
/// table because the method table's static signature
/// carries a fixed param count (1) and the generic arg-
/// count check below would reject 2-arg calls. ssa_lower
/// picks up the 2-arg shape and emits a then→catch
/// chain at the call site.
pub(super) fn try_then_two_arg(
    checker: &mut Checker,
    ast: &Ast,
    callee: &ExprId,
    args: &[ExprId],
) -> Option<Result<Type, String>> {
    if let Expr::Member {
        obj: src_id,
        name: m_name,
    } = ast.get_expr(*callee)
        && m_name == "then"
        && args.len() == 2
    {
        let src_ty = match crate::check::receiver_type(checker, ast, *src_id) {
            Ok(t) => t,
            Err(e) => return Some(Err(e)),
        };
        /* the two-arg station also admits Any-inner
         * (`Promise<any>` from a bare-any source) and Array-inner
         * (the `Promise.all(...)` result) receivers, mirroring the
         * 1-arg lanes (P10.7 / P10.2-A4): the lowering's two-arg
         * station is receiver-generic (per-slot PARAM_ANY, kernel
         * boxes by the source's repr stamp), so the checker was the
         * only gate. Non-any-param handlers over Any/Array inner
         * still need the exact `(T) => T` shape — same posture as
         * the 1-arg Any lane. */
        /* Struct / Undefined / Void inners join the
         * two-arg station. The async-generator method trio desugars
         * to `Promise.resolve({value, done})`, so every
         * `gen().next().then(onOk, onErr)` receiver is
         * Promise(Struct([...])) — the largest test262 wall (1014
         * cases) was this arm refusing it. The station itself has
         * been receiver-generic already (per-slot
         * PARAM_ANY, kernel boxes by the cell's repr stamp; the
         * struct mint stamps REPR_HEAP); the checker was again the
         * only gate. Undefined / Void ride along for the chain's
         * second hop: a Void-returning first handler answers
         * Promise(Undefined), which `.then($DONE, $DONE)` then
         * receives. */
        if let Type::Promise(inner) = &src_ty
            && matches!(
                **inner,
                Type::Number
                    | Type::String
                    | Type::Boolean
                    | Type::Any
                    | Type::Array(_)
                    | Type::Struct(_)
                    | Type::ClassRef(_)
                    | Type::Undefined
                    | Type::Void
                    // a two-handler `.then` whose legs differ by an
                    // undefined; the kernel stamps each settle
                    | Type::Nullable(_, _)
                    // `fetch`'s, a heap cell like a struct's
                    | Type::Object("Response")
            )
        {
            let inner_ty = (**inner).clone();
            let expected_cb = Type::Function(vec![inner_ty.clone()], Box::new(inner_ty.clone()));
            /* either handler
             * may also be `(v: any) => R` (the knife-2 admit,
             * per-slot): the lowering's two-arg station marks each
             * PARAM_ANY independently. Each leg answers its own
             * handler's return ([`two_leg_result`] joins them). */
            let mut legs = [inner_ty.clone(), inner_ty.clone()];
            for (i, a) in args.iter().enumerate() {
                let aty = match checker.type_of(ast, *a) {
                    Ok(t) => t,
                    Err(e) => return Some(Err(e)),
                };
                if let Type::Function(params, ret) = &aty
                    && params.len() == 1
                    && matches!(params[0], Type::Any)
                {
                    // a throw-only leg (`never`) settles nothing:
                    // `two_leg_result` leaves it out of the union
                    legs[i] = (**ret).clone();
                    continue;
                }
                // A handler whose parameter matches T, or that has
                // none, may return ANYTHING: §27.2.5.4 makes the return
                // the next cell's fulfilment value, not another T
                // (`p.then((v: number) => { console.log(v) }, …)`). A
                // `Promise<any>` receiver bounds no parameter (TS
                // admits `(p as Promise<any>).then((v: string) => …)`),
                // but a typed lane then settles `any`: a value that
                // does not fit runs the any twin, and
                // `(v: number) => v + 1` handed "s" returns "s1".
                if let Type::Function(params, ret) = &aty
                    && (params.is_empty()
                        || (params.len() == 1 && (params[0] == inner_ty || inner_ty == Type::Any)))
                {
                    let twin = inner_ty == Type::Any && params.first().is_some_and(twin_lane);
                    if twin {
                        checker.record_then_bare(ast, *a);
                    }
                    legs[i] = match &**ret {
                        _ if twin => Type::Any,
                        Type::Void => Type::Undefined,
                        other => other.clone(),
                    };
                    continue;
                }
                if aty != expected_cb {
                    return Some(Err(format!(
                        "Promise.then arg {i}: expected {:?}, got {aty:?}",
                        expected_cb
                    )));
                }
            }
            return Some(Ok(promise_of(&two_leg_result(legs))));
        }
    }
    None
}
