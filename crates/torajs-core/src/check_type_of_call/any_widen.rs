//! The any-widen wedge family shared by
//! [`super::general::arg_admitted`] — the r380 heap-typed half of TS
//! any-assignability at the call boundary, the r381 `as`-cast peel in
//! front of it, and the site recorder + clonability gate both the
//! `Array(Any)` and the plain-`Any` wedges write through.
//!
//! The family answers one question: may this call site be retargeted
//! to a callee clone with param `i` widened?

use crate::ast::{Ast, ExprId};
use crate::check::{Checker, Type, WidenTarget};

mod callee;
pub(crate) mod caller_dflt;
pub(crate) mod member;
mod scalar_keep;

use callee::clonable_read_slot;
pub(crate) use callee::lifted_closure_alias;
pub(super) use callee::{clonable_decl, clonable_read};

/// r380 — the heap-typed half of TS any-assignability at the call
/// boundary (`const a: any = fn; takes(a)` against
/// `takes(f: () => void)`). A caller-side unbox is the wrong shape
/// here: an `Any` slot holding a Function / Struct / Map has no
/// scalar to coerce into, and taxing every typed reader with a kind
/// check costs the hot path. So the CALLEE moves instead — the same
/// monomorph channel the `Array(Any)` wedge rides, with the param
/// widened to plain `any` so the clone's body re-checks and re-lowers
/// through the any-tier lanes (probe: Function / Array / Struct /
/// Map / Set / class instance all answer bun-equal once the param is
/// spelled `any` by hand, and a non-callable behind `any` still
/// throws where bun throws). Typed callers keep the original decl —
/// zero hot-path cost.
///
/// A `string` / `number` / `boolean` / `bigint` param widens too: the
/// caller-side ToString / ToNumber / ToBoolean / ToBigInt would hand the
/// body the text "null", a NaN, a `true` or a TypeError for an argument
/// of another kind, where §10.2.1.3 binds the parameter to the value
/// passed. The lowering splits such a call at run time, so an argument
/// of the parameter's kind still runs the typed body. The call checker
/// asks this before its scalar coerce, so a callee the lane cannot
/// clone keeps the coerce, as do the params
/// [`scalar_keep::keeps_scalar_coerce`] names.
///
/// The excluded param types are the ones that must NOT reach here:
/// `Any` needs nothing, and `Rest` / `TypeVar` name shapes the clone
/// lane cannot serve (`widenable_fn_decl` rejects rest params and
/// generic decls anyway — the match keeps the intent readable).
#[allow(clippy::too_many_arguments)]
pub(super) fn any_into_heap_param(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: &ExprId,
    arg_ty: &Type,
    param_ty: &Type,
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
    let crate::ast::Expr::Ident(n) = ast.get_expr(*callee) else {
        return false;
    };
    let Some(n) = clonable_read(checker, ast, n, i) else {
        return false;
    };
    if !caller_dflt::admits(checker, ast, eid, &n, (param_ty, i)) {
        return false;
    }
    record_widen_site(checker, eid, &n, i, WidenTarget::Scalar);
    true
}

/// An argument that may carry a value of another kind than it types as
/// (`num_width::hidden_any`: an element of a typed array whose alias
/// escaped into the `any` world, a binding retyped `any`) into a
/// `number` / `boolean` / `string` parameter: the typed slot would
/// convert it where §10.2.1.3 binds it as passed, so the call takes
/// the clone with that parameter `any`. A `__dispatch_` stub only
/// forwards: its call widens the bodies the receiver may run.
pub(super) fn hidden_any_into_scalar_param(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: &ExprId,
    arg_id: &ExprId,
    param_ty: &Type,
    i: usize,
) -> bool {
    if !checker.hidden_any_args.contains(arg_id)
        || !matches!(param_ty, Type::Number | Type::Boolean | Type::String)
    {
        return false;
    }
    let crate::ast::Expr::Ident(n) = ast.get_expr(*callee) else {
        return false;
    };
    if n.starts_with("__dispatch_") {
        return member::widen_method_site(checker, ast, eid, callee, param_ty, i);
    }
    let Some(n) = clonable_read(checker, ast, n, i) else {
        return false;
    };
    if crate::ast::desugar_generators_any_twin::generator_any_twin_barred(ast, &n) {
        return false;
    }
    record_widen_site(checker, eid, &n, i, WidenTarget::Scalar);
    true
}

/// RFC 20260802 `Array(Any)` → typed `Array(T)` wedge, the container
/// twin of [`any_into_heap_param`]: `var seq = []; seq.push(1);
/// f(seq)` against `f(xs: number[])` is TS any-assignability. Same
/// monomorph backing — the site is recorded and the callee clone's
/// param is widened to `any[]`, so a typed reader never faces the
/// NaN-boxed block. Gated to the one callee shape the clone+retarget
/// lane handles; everything else stays loud.
#[allow(clippy::too_many_arguments)]
pub(super) fn arr_any_into_typed_arr_param(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: &ExprId,
    arg_ty: &Type,
    param_ty: &Type,
    i: usize,
) -> bool {
    if !matches!(param_ty, Type::Array(el) if !matches!(**el, Type::Any))
        || !matches!(arg_ty, Type::Array(el) if matches!(**el, Type::Any))
    {
        return false;
    }
    let crate::ast::Expr::Ident(n) = ast.get_expr(*callee) else {
        return false;
    };
    // the array `apply_rest_args` packed for a rest parameter is that
    // parameter's whole value, and an `any[]` rest is what the clone
    // then declares
    let rest_ok = ast.rest_packed_sites.contains_key(&eid);
    let Some(n) = clonable_read_slot(checker, ast, n, i, rest_ok) else {
        return false;
    };
    record_widen_site(checker, eid, &n, i, WidenTarget::Arr);
    true
}

/// The type UNDER an `as` cast, or None when the argument is not one.
/// The cast erases nothing at run time (`lower_as_cast` hands on the
/// value itself), so both widen wedges re-run against what is beneath.
pub(super) fn as_cast_inner_ty(checker: &mut Checker, ast: &Ast, arg_id: &ExprId) -> Option<Type> {
    let crate::ast::Expr::As { expr, .. } = ast.get_expr(*arg_id) else {
        return None;
    };
    checker.type_of(ast, *expr).ok()
}

/// Record one param's widen plan on the call site both any-widen
/// wedges share. First writer per index wins: an index already
/// planned cannot be re-targeted, and the two wedges are mutually
/// exclusive on `arg_ty` anyway (`Array(Any)` vs plain `Any`).
pub(super) fn record_widen_site(
    checker: &mut Checker,
    eid: ExprId,
    callee_name: &str,
    i: usize,
    target: WidenTarget,
) {
    let name = callee_name.to_string();
    let entry = checker
        .any_widen_mono_sites
        .entry(eid)
        .or_insert_with(|| (name, Vec::new()));
    if !entry.1.iter().any(|(j, _)| *j == i) {
        entry.1.push((i, target));
    }
}
