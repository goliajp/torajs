//! A call through a function face asserted on an `any` value
//! (`(a as () => T)()`, `(f as any as () => T)()`).
//!
//! The assertion promises nothing about the function the value holds:
//! it may take other parameters, or be a `=> void` slot's literal whose
//! native entry releases its value. So the call rides the boxed entry,
//! which unboxes per the function's own face and answers what it
//! returns, and types `any`.
//!
//! A face asserted on a typed receiver's field read that is the field's
//! own face (`(o.f as () => string)()` of a field `f: () => string`)
//! says what the function there is. Parentheses keep the Reference
//! (§13.2.10), so the call is `o.f()`, and it takes the typed lane,
//! which calls with the receiver as `this`. A class method's call is
//! decided at the class desugar's speculative rewrite (`cm_demote`).

use crate::ast::type_ann::marker;
use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

/// Is `callee` such an assertion? Records call `eid` as typed `any`.
pub(super) fn on_any(checker: &mut Checker, ast: &Ast, eid: ExprId, callee: ExprId) -> bool {
    let asserted = !checker.widen_ret_declared
        && matches!(ast.get_expr(callee), Expr::As { expr, ty_ann }
            if !marker::is_nonnull(ty_ann) && matches!(checker.expr_types.get(expr), Some(Type::Any)));
    if asserted {
        checker.widen_ret_any.insert(eid);
        checker.fn_slot_ret.any.insert(eid);
    }
    asserted
}

/// The member read that call `eid` through `callee` calls as: an
/// assertion (not only `!`) on a data field read off a receiver typed
/// as an object or a class instance, naming the field's own function
/// face. Records the call; answers `callee` itself otherwise.
pub(crate) fn method_callee(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: ExprId,
) -> ExprId {
    if !matches!(ast.get_expr(callee), Expr::As { ty_ann, .. } if !marker::is_nonnull(ty_ann)) {
        return callee;
    }
    let mut member = callee;
    while let Expr::As { expr, .. } = ast.get_expr(member) {
        member = *expr;
    }
    let Expr::Member { obj, name } = ast.get_expr(member) else {
        return callee;
    };
    let Ok(face @ Type::Function(..)) = checker.type_of(ast, callee) else {
        return callee;
    };
    // a data field of the receiver's layout holding that very face; an
    // accessor's answer is no field (`get g()`), nor is a class method,
    // which the class desugar already calls statically
    let Some(recv @ (Type::Struct(_) | Type::ClassRef(_))) = checker.expr_types.get(obj) else {
        return callee;
    };
    let fields = crate::check::resolve_class_ref(
        recv,
        &checker.class_structs,
        &checker.aliases,
        &checker.generic_alias_decls,
    );
    let field = match &fields {
        Type::Struct(fs) => fs.iter().any(|(k, t)| *k == name.as_str() && *t == face),
        _ => false,
    };
    let accessor = ast
        .accessor_getters
        .keys()
        .any(|(_, p)| *p == name.as_str());
    if !field || accessor || checker.expr_types.get(&member) != Some(&face) {
        return callee;
    }
    checker.fn_slot_ret.asserted_methods.insert(eid, member);
    member
}

/// Point each call [`method_callee`] recorded at the member read it
/// calls as, in the program lowering reads.
pub(crate) fn strip(ast: &mut Ast, calls: &std::collections::HashMap<ExprId, ExprId>) {
    for (&call, &member) in calls {
        let mut peeled = match ast.exprs.get(call.0 as usize) {
            Some(Expr::Call { callee, .. }) => *callee,
            _ => continue,
        };
        while let Expr::As { expr, .. } = ast.get_expr(peeled) {
            peeled = *expr;
        }
        if peeled != member {
            continue;
        }
        if let Some(Expr::Call { callee, .. }) = ast.exprs.get_mut(call.0 as usize) {
            *callee = member;
        }
    }
}
