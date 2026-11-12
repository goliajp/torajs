//! An `any` argument into a parameter of a class method the
//! desugar left to be resolved by the receiver: a name unrelated classes
//! each declare (`recv.m(v)`), or one a hierarchy overrides
//! (`__dispatch_m(recv, v)`).

use std::collections::{BTreeMap, BTreeSet};

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type, WidenTarget};
use crate::check_assignable::class_crossing::{noted, slot_bodies};

/// `recv.m(v)` / `__dispatch_m(recv, v)` with `v: any` into a `number`
/// / `string` / `boolean` / `bigint` parameter of the method, or into a
/// heap-typed one. The typed slot would convert the argument (or take
/// its bits as the heap value), where §10.2.1.3 binds it as passed, so
/// the call takes the any-widen clone of the body the receiver's static
/// class resolves the name to. When the receiver may hold an instance
/// that runs another body (an override below the class, a class
/// admitted into it), the clone pass gives each of those bodies its own
/// clone too ([`site_bodies`]), and the lowering picks one by the
/// instance's class.
pub(in crate::check_type_of_call) fn any_into_method_param(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: &ExprId,
    (param_ty, arg_ty): (&Type, &Type),
    i: usize,
) -> bool {
    if !matches!(arg_ty, Type::Any)
        || matches!(
            param_ty,
            Type::Any | Type::Void | Type::Rest(_) | Type::TypeVar(_)
        )
    {
        return false;
    }
    widen_method_site(checker, ast, eid, callee, param_ty, i)
}

/// Retarget the by-name method call `eid` to the any-widen clone of
/// the body its receiver's static class resolves the name to, for
/// argument `i` into a parameter typed `param_ty`; false when the call
/// is no method site or a body cannot be cloned.
pub(in crate::check_type_of_call) fn widen_method_site(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: &ExprId,
    param_ty: &Type,
    i: usize,
) -> bool {
    let Some((recv, method, slot)) = method_site(ast, eid, callee, i) else {
        return false;
    };
    let Some(bodies) = bodies_of(checker, ast, recv, method, &noted()) else {
        return false;
    };
    let Some(target) = bodies.first().cloned() else {
        return false;
    };
    let mut names = Vec::with_capacity(bodies.len());
    for b in &bodies {
        let Some(n) = super::clonable_callee(checker, ast, b, slot) else {
            return false;
        };
        names.push(n);
    }
    if names
        .iter()
        .any(|n| super::scalar_keep::keeps_scalar_coerce(ast, eid, n, param_ty))
    {
        return false;
    }
    super::record_widen_site(checker, eid, &target, slot, WidenTarget::Scalar);
    true
}

/// The receiver, method name and the method's parameter slot (past the
/// receiver) of a by-name call `recv.m(…)` / `__dispatch_m(recv, …)`
/// whose argument `i` this is.
fn method_site<'a>(
    ast: &'a Ast,
    eid: ExprId,
    callee: &ExprId,
    i: usize,
) -> Option<(ExprId, &'a str, usize)> {
    match ast.get_expr(*callee) {
        Expr::Member { obj, name } => Some((*obj, name.as_str(), i + 1)),
        Expr::Ident(n) => {
            let m = n.strip_prefix("__dispatch_")?;
            let Expr::Call { args, .. } = ast.get_expr(eid) else {
                return None;
            };
            Some((*args.first()?, m, i))
        }
        _ => None,
    }
}

/// The bodies of `method` a receiver `recv` may run, the one its static
/// class resolves the name to first (when that is no abstract
/// declaration's).
fn bodies_of(
    checker: &Checker,
    ast: &Ast,
    recv: ExprId,
    method: &str,
    crossings: &BTreeMap<String, BTreeSet<String>>,
) -> Option<Vec<String>> {
    let recv_ty = checker.expr_types.get(&recv)?;
    let cname = crate::check_type_of_member_accessor::class_name_of(recv_ty, ast)?;
    let rows = slot_bodies(ast, crossings, &cname, method)?;
    let own = (rows.iter())
        .find(|(_, cs)| cs.contains(&cname))
        .map(|(b, _)| b.clone());
    let rest = rows.into_keys().filter(|b| own.as_ref() != Some(b));
    Some(own.clone().into_iter().chain(rest).collect())
}

/// The bodies other than `target` (the one call `eid` was retargeted
/// to) whose clones the call may run: every body its receiver may hold
/// an instance of, with the crossings noted so far.
pub(crate) fn site_bodies(checker: &Checker, ast: &Ast, eid: ExprId, target: &str) -> Vec<String> {
    let Expr::Call { callee, .. } = ast.get_expr(eid) else {
        return Vec::new();
    };
    let Some((recv, method, _)) =
        method_site(ast, eid, callee, 0).filter(|_| target.starts_with("__cm_"))
    else {
        return Vec::new();
    };
    let bodies = bodies_of(checker, ast, recv, method, &noted()).unwrap_or_default();
    bodies.into_iter().filter(|b| b != target).collect()
}
