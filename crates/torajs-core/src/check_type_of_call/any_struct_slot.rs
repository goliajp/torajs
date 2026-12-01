//! An `any` argument into a typed parameter of a function value:
//! `const f: (p: P) => string = show; f(a)`, a callback parameter
//! `cb(a)`, a local closure `g(a)`, a field `o.f(a)`, an element
//! `fs[0](a)`, a call's result `pick()(a)`.
//!
//! §10.2.1.3 binds the argument as passed and §13.3.2.1 makes `p.x` a
//! [[Get]] on whatever `p` holds, so the call has a run-time meaning
//! for every value `a` can hold; refusing it narrows the language. A
//! direct call to a declared function takes the clone with that
//! parameter `any` ([`super::any_widen`]), and so does a call through
//! a `const` binding of one: the binding can only hold that function.
//! The callee resolves by scope (`Checker::callee_at`, §9.4.2): a local
//! binding that shares a top-level function's name holds a value, and
//! a `const n = f` binding holds the `f` its initializer read where the
//! binding was declared.
//!
//! Any other function value has no single declaration to clone. Its
//! call rides the value's boxed entry, the lane every call through
//! `any` takes: the adapter tests each slot (a cell of the slot's
//! layout, class or heap family, an array block of the slot's element
//! kinds, a string, a number) and runs the typed body when every
//! argument is one the body can read, the value's all-`any` twin
//! otherwise (`check_monomorph_any_widen::struct_escape`). A fn-typed
//! slot's call always goes to the twin. The call and the callee are
//! recorded (`fn_face::record_boxed_call`) so the closures it may hold
//! get that twin, and the lowering reads that record alone. The twin
//! answers what its body computes from the argument as passed, so the
//! call types `any`, as a retargeted call does
//! ([`super::any_widen_ret`]).
//!
//! A value of a closure no twin is minted for refuses the program
//! (`struct_escape::boxed_reach`), as the call was refused before.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Callee, Checker, Type, WidenTarget};

/// How an admitted call reaches its callee.
pub(super) enum Route {
    /// Retargeted to the clone of the one declared function the
    /// binding holds.
    Clone,
    /// Through the value's boxed entry.
    Boxed,
}

/// May call `eid` hand `any` argument `arg_ty` to the typed parameter
/// `i`, `param_ty`, of the function value `callee` names? Records the
/// clone site or the boxed call when it may.
pub(super) fn admit(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: ExprId,
    i: usize,
    arg_ty: &Type,
    param_ty: &Type,
) -> Option<Route> {
    // a promise of `any` into a `Promise<T>` slot is the same question
    let promise_any = matches!(arg_ty, Type::Promise(t) if matches!(**t, Type::Any));
    let arg_in = matches!(arg_ty, Type::Any) || promise_any && matches!(param_ty, Type::Promise(_));
    if !arg_in || !tested_slot(param_ty) {
        return None;
    }
    let Expr::Ident(n) = ast.get_expr(callee) else {
        // a stored function value with no declaration in sight
        let boxed = super::fn_face::box_unseen_call(checker, ast, eid, callee);
        return boxed.then_some(Route::Boxed);
    };
    let face = match checker.callee_at(ast, n) {
        Callee::ConstOf(f) => {
            if let Some(target) = super::any_widen::clonable_decl(checker, ast, &f, i) {
                let widen = match promise_any {
                    true => WidenTarget::Promise,
                    false => WidenTarget::Scalar,
                };
                super::any_widen::record_widen_site(checker, eid, &target, i, widen);
                return Some(Route::Clone);
            }
            binding_face(checker, n)?
        }
        Callee::Value(face) => face,
        _ => return None,
    };
    checker.boxed_callees.by_name.insert(n.clone(), face);
    super::fn_face::record_boxed_call(checker, ast, eid, callee);
    Some(Route::Boxed)
}

/// A parameter type whose slot the boxed entry's adapter tests before
/// the typed body takes the argument (`ssa_lower_boxed_entry::probe`),
/// or hands to the twin outright (a fn-typed slot, a `Promise<T>` slot
/// whose settled value no test at the call can prove). A `boolean` or
/// `bigint` slot keeps the caller's conversion.
fn tested_slot(t: &Type) -> bool {
    match t {
        Type::Promise(inner) => crate::check_type_of_call_promise_then::typed_lane(inner),
        _ => matches!(
            t,
            Type::Function(..)
                | Type::ClassRef(_)
                | Type::Struct(_)
                | Type::Map(..)
                | Type::Set
                | Type::Array(_)
                | Type::String
                | Type::Number
        ),
    }
}

/// The parameter types the binding `n` is typed with here.
fn binding_face(checker: &Checker, n: &str) -> Option<Vec<Type>> {
    let ty = match checker.scopes.iter().rev().find_map(|s| s.get(n)) {
        Some(info) => Some(&info.ty),
        None => checker.globals.get(n),
    };
    match ty {
        Some(Type::Function(params, _)) => Some(params.clone()),
        _ => None,
    }
}

/// The type of call `eid`, whose callee declares return `ret`, once
/// [`admit`] routed one of its arguments through the boxed entry.
pub(super) fn call_ret_face(checker: &mut Checker, eid: ExprId, ret: Type) -> Type {
    if checker.widen_ret_declared
        || matches!(ret, Type::Void | Type::Never | Type::Undefined | Type::Any)
    {
        return ret;
    }
    checker.widen_ret_any.insert(eid);
    checker.fn_slot_ret.any.insert(eid);
    Type::Any
}
