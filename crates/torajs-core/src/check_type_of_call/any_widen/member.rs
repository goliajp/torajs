//! An `any` argument into a scalar parameter of a class method the
//! desugar left to be resolved by the receiver: a name unrelated classes
//! each declare (`recv.m(v)`), or one a hierarchy overrides
//! (`__dispatch_m(recv, v)`).

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type, WidenTarget};

/// `recv.m(v)` / `__dispatch_m(recv, v)` with `v: any` into a `number`
/// / `string` / `boolean` / `bigint` parameter of the method. The typed
/// slot would convert the argument, where §10.2.1.3 binds it as passed,
/// so the call takes the any-widen clone of the body the receiver's
/// static class resolves the name to, when no class below it declares
/// the name again (the lowering then calls that body directly). With an
/// override below, the call reaches the bodies through the receiver's
/// vtable slot, which has no clone to go to.
pub(in crate::check_type_of_call) fn any_into_method_scalar_param(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: &ExprId,
    (param_ty, arg_ty): (&Type, &Type),
    i: usize,
) -> bool {
    if !matches!(arg_ty, Type::Any)
        || !matches!(
            param_ty,
            Type::Number | Type::String | Type::Boolean | Type::BigInt
        )
    {
        return false;
    }
    let (recv, method, slot) = match ast.get_expr(*callee) {
        Expr::Member { obj, name } => (*obj, name.as_str(), i + 1),
        Expr::Ident(n) => {
            let (Some(m), Expr::Call { args, .. }) =
                (n.strip_prefix("__dispatch_"), ast.get_expr(eid))
            else {
                return false;
            };
            let Some(&recv) = args.first() else {
                return false;
            };
            (recv, m, i)
        }
        _ => return false,
    };
    let Some(target) = resolved_body(checker, ast, recv, method) else {
        return false;
    };
    let Some(n) = super::clonable_callee(checker, ast, &target, slot) else {
        return false;
    };
    if super::scalar_keep::keeps_scalar_coerce(ast, eid, &n, param_ty) {
        return false;
    }
    super::record_widen_site(checker, eid, &n, slot, WidenTarget::Scalar);
    true
}

/// The body a call of `method` on `recv` runs for every instance the
/// receiver's static class admits: the `__cm_` body of the nearest
/// declaring class at or above it, when no class below declares the
/// name again.
fn resolved_body(checker: &Checker, ast: &Ast, recv: ExprId, method: &str) -> Option<String> {
    let owners = ast.method_owners.get(method)?;
    let recv_ty = checker.expr_types.get(&recv)?;
    let cname = crate::check_type_of_member_accessor::class_name_of(recv_ty, ast)?;
    let parents = &ast.class_parents;
    let below = (owners.iter())
        .any(|o| *o != cname && crate::ast::method_owner_is_in_chain(parents, &cname, o));
    if below {
        return None;
    }
    let mut cur = Some(cname);
    while let Some(c) = cur {
        if owners.contains(&c) {
            return Some(format!("__cm_{c}__{method}"));
        }
        cur = parents.get(&c).cloned().flatten();
    }
    None
}
