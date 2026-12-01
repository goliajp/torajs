//! `Promise<T>.then` / `Promise<T>.catch` early-route arms
//! extracted from
//! [`crate::check_type_of_call::check`]'s top-level
//! `if let Expr::Member { … } …` cascade (chunk 207 — first
//! sub-batch of check_type_of_call.rs per-shape decomposition;
//! main file is the largest remaining file-size debt at
//! 4400 LOC).
//!
//! Covers the 4 early-route Promise.then/catch arms that
//! must run BEFORE the regular Member-method-table dispatch
//! because the method table's static signature carries fixed
//! arg count (1) and inner T constraint (homogeneous T==T):
//!
//! - T-19.l — `Promise<T>.then(onOk, onRejected)` 2-arg form
//!   (T ∈ Number / String / Boolean). Spec equivalent of
//!   `.then(onOk).catch(onRejected)`; ssa_lower emits a
//!   then→catch chain at the call site.
//! - T-19.o — heterogeneous `Promise<T>.then(cb)` /
//!   `.catch(cb)` where cb's return type U may differ from T
//!   (per ES2015). Includes the P10.7 `Promise<Any>` sub-arm
//!   (cb takes Any, returns any type → Promise<R>).
//! - P10.2-A1.1 — `Promise<Undefined>.then(cb)` /
//!   `.catch(cb)` for the 0-arg ctor (`Promise.resolve()` /
//!   `.reject()`); cb sig is `() => U`, result Promise<U> or
//!   Promise<Undefined> for Void/Undefined return.
//! - P10.2-A4 — `Promise<Array<U>>.then(cb)` / `.catch(cb)`
//!   for the `Promise.all<T>(…)` result; cb sig is
//!   `(arr: Array<U>) => V`.
//!
//! `.finally` is intentionally NOT handled here — its cb is
//! `() => void` per spec and the regular method-table arm
//! already covers that shape.
//!
//! Returns `Some(Ok(_))` on match success, `Some(Err(_))` on
//! cb shape mismatch within a matched pattern (e.g.
//! Promise<Undefined>.then with non-0-arg cb), and `None`
//! when none of the 4 patterns match (so the main `check`
//! falls through to the next early-route block or the
//! regular dispatch).

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};
use array::try_then_array;
use legs::two_leg_result;
pub(crate) use legs::{twin_lane, typed_lane};
pub(crate) use route::{is_reject_mint, try_match};
use two_arg::try_then_two_arg;

mod array;
mod legs;
mod route;
mod two_arg;

/// The result type of a `.then` / `.catch` whose handler returns `ret`.
///
/// §27.2.1.3.2 — the derived promise ADOPTS a thenable the handler
/// returns rather than fulfilling with it, so a `(T) => Promise<U>`
/// handler answers `Promise<U>`, never `Promise<Promise<U>>`. This is
/// the type-side half of `torajs-promise/src/then_adopt.rs`: the two
/// must agree, or the checker hands the next handler a promise the
/// runtime already unwrapped.
///
/// One level is all that can occur — the collapse runs at every mint,
/// so a nested inner is itself already collapsed.
///
/// A handler that only throws (`never`) settles nothing on the
/// fulfilled leg: the derived promise rejects (§27.2.2.1 step 8), and
/// what it would have fulfilled with is the undefined a void handler
/// answers — the typed-parameter arms have always said so, and the
/// promise it names must still take `.then` / `.catch` / `.finally`,
/// which a `Promise<never>` in this lattice does not.
pub(crate) fn promise_of(ret: &Type) -> Type {
    match ret {
        Type::Promise(inner) => Type::Promise(inner.clone()),
        Type::Never => Type::Promise(Box::new(Type::Undefined)),
        other => Type::Promise(Box::new(other.clone())),
    }
}

/// T-19.o (v0.5.0) — generic `Promise<T>.then(cb)` /
/// `.catch(cb)` where cb's return type U may differ
/// from T (per ES2015). Routed here BEFORE the
/// method-table because the table's static signature
/// fixes T == U. We probe cb's actual signature: if
/// its param matches T and its return is a primitive
/// the runtime helper can pack through i64 (Number /
/// String / Boolean), the result is Promise<U>.
///
/// `.finally` is intentionally not handled here —
/// its cb is `() => void` per spec and the table arm
/// already covers that shape.
fn try_then_heterogeneous(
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
        // P10.7 — `Promise<Any>.then(cb)` accepts any
        // callable taking Any and returning ANY type
        // (including Void — e.g. `.then(v =>
        // console.log(v))`). Result is `Promise<R>` where
        // R is the cb's actual return type, mirroring the
        // spec: `Promise<any>.then((v) => U): Promise<U>`.
        if let Type::Promise(inner) = &src_ty
            && matches!(**inner, Type::Any)
        {
            let cb_ty = match checker.type_of(ast, args[0]) {
                Ok(t) => t,
                Err(e) => return Some(Err(e)),
            };
            if let Type::Function(params, ret) = &cb_ty
                && params.len() == 1
                && matches!(params[0], Type::Any)
            {
                return Some(Ok(promise_of(ret)));
            }
            // a typed handler takes the method table's `(Any) => Any`;
            // a value its lane cannot hold runs its any twin
            if let Type::Function(params, _) = &cb_ty
                && params.len() == 1
                && twin_lane(&params[0])
            {
                checker.record_then_bare(ast, args[0]);
            }
        }
        /* rotation 233 — Struct joins the 1-arg lane for the same
         * reason as the two-arg station above: the async-generator
         * `.next()` result is Promise(Struct([...])), and
         * `p.next().then(cb)` handlers over it are either any-param
         * (boxed per the REPR_HEAP stamp), 0-arg, or
         * `(r: {value, done}) => U` — all three shapes this arm
         * already admits; only the receiver gate refused. */
        if let Type::Promise(inner) = &src_ty
            && matches!(
                **inner,
                Type::Number
                    | Type::String
                    | Type::Boolean
                    | Type::Struct(_)
                    | Type::ClassRef(_)
                    | Type::Object("Response")
            )
        {
            let inner_ty = (**inner).clone();
            let cb_ty = match checker.type_of(ast, args[0]) {
                Ok(t) => t,
                Err(e) => return Some(Err(e)),
            };
            /* RFC 20260720-promise-any-cb knife 2 — `(v: any) => R`
             * over a typed Promise<T>: TS any-parameter
             * contravariance admits the handler against any T; the
             * lowering marks it PARAM_ANY so the kernel boxes the
             * settled value per the source's repr stamp (knife 1).
             * Result mirrors the P10.7 Any-inner lane:
             * `Promise<R>` from the cb's actual return type
             * (including Void — aligns with the kernel's REPR_VOID
             * ret handling). */
            if let Type::Function(params, ret) = &cb_ty
                && params.len() == 1
                && matches!(params[0], Type::Any)
            {
                return Some(Ok(promise_of(ret)));
            }
            if let Type::Function(params, ret) = &cb_ty
                && params.len() == 1
                && (params[0] == inner_ty
                    || crate::check::handler_param_admits(&params[0], &inner_ty))
                && matches!(
                    **ret,
                    Type::Number
                        | Type::String
                        | Type::Boolean
                        | Type::Void
                        | Type::Undefined
                        | Type::Any
                        // A handler returning a promise is the adopted
                        // shape (§27.2.1.3.2) — `promise_of` collapses
                        // it, so this lane answers Promise<U> for a
                        // `(T) => Promise<U>` handler. It moves as a
                        // cell through the kernel's REPR_HEAP return,
                        // the same slot the other admits use — and so
                        // does any other heap value the handler
                        // returns; the any-parameter lane above has
                        // always carried them.
                        | Type::Promise(_)
                        | Type::Array(_)
                        | Type::Struct(_)
                        | Type::ClassRef(_)
                )
                && **ret != inner_ty
            {
                /* Heterogeneous T → U accepted; result is
                 * Promise<U>. Same-T case falls through to
                 * the method-table arm below (which still
                 * handles the common `(T) => T` shape).
                 * Void is TS callback-return variance —
                 * `(v: T) => void` is the plain side-effect
                 * handler (bun runs it); the kernel's
                 * REPR_VOID ret stamp zeroes the result leg
                 * (knife 1), same as the any-param lane. */
                return Some(Ok(promise_of(ret)));
            }
            // A handler that declares NO parameter. §27.2.5.4 hands
            // the settled value to onFulfilled as one argument; how
            // many the handler declares is its own business, and
            // `p.then(() => { … })` is the everyday side-effect
            // shape. The `Promise<Undefined>` arm below has admitted
            // it since P10.2-A1.1 and documents why it is safe —
            // the kernels call through `int64_t (*)(int64_t)` either
            // way, so a 0-arg handler just ignores its argument
            // slot. Only the typed receivers still refused, with
            // "expected Function([Number], Number), got
            // Function([], Void)".
            if let Type::Function(params, ret) = &cb_ty
                && params.is_empty()
            {
                let result_inner = match &**ret {
                    Type::Void | Type::Never => Type::Undefined,
                    other => other.clone(),
                };
                return Some(Ok(promise_of(&result_inner)));
            }
        }
    }
    None
}
