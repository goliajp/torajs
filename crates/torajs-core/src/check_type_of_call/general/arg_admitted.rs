//! The per-argument admit predicate of the general call checker, split
//! out of `general.rs`.

use super::container_admit::container_admitted;
use super::defaulted_param::nullable_into_defaulted_param;
use crate::ast::{Ast, ExprId};
use crate::check::{Checker, Type};
use crate::check_type_of_call::any_struct_slot::admit;
use crate::check_type_of_call::any_widen::member::any_into_method_param;
use crate::check_type_of_call::any_widen::{
    any_into_heap_param, arr_any_into_typed_arr_param, as_cast_inner_ty,
    hidden_any_into_scalar_param,
};
use crate::check_type_of_call::fn_face::{box_census_arg, fn_face_into_fn_param, held_face};
use by_rule::{callback_admitted, reordered_into_class_param};

mod by_rule;

/// Per-arg admit predicate — strict equality plus the accumulated
/// carve-out wedges (chunk 762 extraction; the wedge stack had
/// grown the loop body past the 200-line fn limit).
#[allow(clippy::too_many_arguments)]
pub(super) fn arg_admitted(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: &ExprId,
    is_class_method: bool,
    i: usize,
    param_ty: &Type,
    arg_ty: &Type,
    arg_id: &ExprId,
) -> bool {
    // only an argument the checker already types as the parameter (or as
    // any) rides the as-passed lane; `id(d[1] + "x")` into a number slot
    // stays the type error it is
    if (arg_ty == param_ty || arg_ty == &Type::Any)
        && hidden_any_into_scalar_param(checker, ast, eid, callee, arg_id, param_ty, i)
    {
        return true;
    }
    let site = (eid, *callee, i, is_class_method);
    if as_cast_admitted(checker, ast, site, param_ty, arg_id) {
        return true;
    }
    if held_face_admitted(checker, ast, eid, callee, i, param_ty, arg_id) {
        return true;
    }
    // a census slot handed on: the parameter holds what it holds (the
    // census records the slot whether or not it decides the admit)
    let census = box_census_arg(checker, ast, (*callee, i), (param_ty, arg_ty, *arg_id));
    if census || param_ty == &Type::Any || arg_ty == param_ty {
        return true;
    }
    if let Some(fits) = crate::iface_witness::class_admit(param_ty, arg_ty) {
        return fits;
    }
    // an array method's element or callback parameter, as the receiver names it
    let written =
        crate::check_assignable::class_crossing::written_param(checker, ast, *callee, param_ty);
    let class_param = written.as_ref().unwrap_or(param_ty);
    let base_this = is_class_method
        && i == 0
        && crate::check_type_of_call::this_return::base_receiver(ast, param_ty, arg_ty);
    if !base_this
        && let Some(fits) = crate::check_assignable::class_crossing::methods_fit(
            class_param,
            arg_ty,
            &checker.class_structs,
        )
    {
        return fits;
    }
    // admitted or not below, the note only widens what a call through
    // the parameter's class guards against; a base class's `this` is no
    // crossing, the instance it holds is the subclass's own
    if !base_this {
        crate::check_assignable::class_crossing::note(class_param, arg_ty, &checker.class_structs);
    }
    if nullable_into_defaulted_param(ast, callee, i, param_ty, arg_ty) {
        return true;
    }
    if is_class_method && i == 0 && crate::check::nullable_receiver_admits(param_ty, arg_ty) {
        return true;
    }
    // a function value of another face: the clone lane re-spells the
    // callee's param in the value's face (`check_type_of_call::fn_face`)
    if crate::check_type_of_call::fn_face::fn_face_into_fn_param(
        checker, ast, eid, callee, arg_ty, param_ty, i,
    ) {
        return true;
    }
    // RFC 20260715-nominal-class-identity — a class instance types as
    // its NAME, so every structural wedge below (subclass prefix,
    // Nullable match, callback subtype, container widen) needs the
    // shape behind it. Two DIFFERENT class names still compare
    // structurally, which is what TS assignability is (a TypeError is
    // assignable to an Error param because its layout is a prefix).
    let as_written = (class_param, arg_ty);
    let param_ty = &crate::check::resolve_class_ref(
        param_ty,
        &checker.class_structs,
        &checker.aliases,
        &checker.generic_alias_decls,
    );
    let arg_ty = &crate::check::resolve_class_ref(
        arg_ty,
        &checker.class_structs,
        &checker.aliases,
        &checker.generic_alias_decls,
    );
    if arg_ty == param_ty {
        return true;
    }
    if rest_value_into_boxed_param(ast, callee, i, param_ty, arg_ty) {
        return true;
    }
    // M5.2 class-method receiver subclass prefix-subtype check extracted
    // to [`crate::check_type_of_call_class_method_subtype`] (chunk 309).
    if crate::check_type_of_call_class_method_subtype::skip(is_class_method, i, arg_ty, param_ty) {
        return true;
    }
    // V3-18 Nullable<T> match wedge extracted to
    // [`crate::check_type_of_call_nullable_match`]
    // (chunk 308).
    if crate::check_type_of_call_nullable_match::matches(param_ty, arg_ty) {
        return true;
    }
    if callback_admitted(checker, param_ty, arg_ty) {
        return true;
    }
    if container_admitted(checker, ast, eid, callee, i, param_ty, arg_ty, arg_id) {
        return true;
    }
    if fn_array_into_fn_array_param(checker, param_ty, arg_ty) {
        return true;
    }
    if any_into_method_param(checker, ast, eid, callee, (param_ty, arg_ty), i)
        || any_into_heap_param(checker, ast, eid, callee, arg_ty, param_ty, i)
        || any_into_scalar_param(checker, ast, site, param_ty, arg_ty)
    {
        return true;
    }
    if matches!(as_written.1, Type::Struct(_)) {
        use super::struct_arg_face::{FaceAdmit, struct_into_struct_param};
        match struct_into_struct_param(
            checker,
            ast,
            (eid, callee),
            (i, *arg_id),
            (param_ty, arg_ty),
        ) {
            FaceAdmit::Cloned => return true,
            FaceAdmit::Refused => return false,
            FaceAdmit::NotMine => {}
        }
    }
    // Chunk 762 — struct-param Nullable-field covariance wedge:
    // `{ inner: { a: 3 } }` / `{ inner: undefined }` into a declared
    // `{ inner?: Inner }` param, riding the same assignability
    // lattice the let-decl lane uses. See
    // [`crate::check_type_of_call_struct_field_covariance`].
    crate::check_type_of_call_struct_field_covariance::matches(checker, param_ty, arg_ty)
        || reordered_into_class_param(checker, base_this, as_written)
}

/// an `as` cast over an `any` value changes what the CHECKER
/// sees and nothing about the runtime repr, so `f(z as P)` used to
/// slip past the equality shortcut and hand a NaN-boxed value to a
/// reader using P's declared offsets (struct fields answered `0` /
/// `null`; a fn-typed param answered SIGBUS). Route it to the same
/// lane the UNCAST spelling takes — the two spellings must not
/// disagree, and that lane is the one whose answers were verified
/// bun-equal.
fn as_cast_admitted(
    checker: &mut Checker,
    ast: &Ast,
    site: Site,
    param_ty: &Type,
    arg_id: &ExprId,
) -> bool {
    let (eid, callee, i, _) = site;
    let Some(inner) = as_cast_inner_ty(checker, ast, arg_id) else {
        return false;
    };
    any_into_heap_param(checker, ast, eid, &callee, &inner, param_ty, i)
        || arr_any_into_typed_arr_param(checker, ast, eid, &callee, &inner, param_ty, i)
        || fn_value_admit(checker, ast, site, &inner, param_ty)
}

/// A call site as the admit wedges read it: the call, its callee, the
/// argument index, and whether the callee is a class method.
type Site = (ExprId, ExprId, usize, bool);

/// A binding typed by its annotation that holds a value of another face
/// hands the callee that face (`fn_face::held_face`).
fn held_face_admitted(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: &ExprId,
    i: usize,
    param_ty: &Type,
    arg_id: &ExprId,
) -> bool {
    held_face(checker, ast, *arg_id)
        .is_some_and(|face| fn_face_into_fn_param(checker, ast, eid, callee, &face, param_ty, i))
}

/// Rotation 365 fn-arg track — a rest-tail closure value (an
/// argv-face fn-expr's public type) admits into a declared
/// closure-typed param ONLY where the argv tier marked that exact
/// (fn, param) boxed (`ast.argv_boxed_params`): the SSA variadic
/// registration then routes the param's direct calls through the
/// boxed dual entry, which serves the reshaped signature the
/// rest-tail type advertises. The return types still pair (a Void
/// param slot discards any return).
fn rest_value_into_boxed_param(
    ast: &Ast,
    callee: &ExprId,
    i: usize,
    param_ty: &Type,
    arg_ty: &Type,
) -> bool {
    if let Type::Function(ps, aret) = arg_ty
        && matches!(ps.last(), Some(Type::Rest(_)))
        && let Type::Function(_, pret) = param_ty
        && (pret.as_ref() == &Type::Void || pret == aret)
        && let crate::ast::Expr::Ident(g) = ast.get_expr(*callee)
        && ast.argv_boxed_params.get(g).is_some_and(|set| {
            ast.stmts.iter().any(|s| {
                matches!(s, crate::ast::Stmt::FnDecl { name, params, .. }
                    if name == g && params.get(i).is_some_and(|p| set.contains(&p.name)))
            })
        })
    {
        return true;
    }
    false
}

/// RFC 20260708-spread-call chunk 2a — TS any-assignability
/// at the call boundary: an Any arg into a scalar / String
/// param is admitted, paired with a caller-side coerce at the
/// lowering lanes. Originally gated to plain Ident callees;
/// r359 extends it to `__cm_` class-method idents and
/// Member-callee shapes — both route through
/// `coerce_args_by_param_tys` (the terminal serves `__cm_`
/// direct calls, and the struct-method dispatch shares the
/// same contract since RFC 20260714 刀 1), so the coerce hook
/// the original gate was missing exists now (probe: plain-fn
/// `f(u)` coerced while `new A().m(u)` stayed a loud reject —
/// bun accepts both). Heap-typed params take the monomorph lane
/// above instead — there is still no caller-side Any→heap unbox
/// helper, and widening the CALLEE's slot removes the need for
/// one. A function value's `string` / `number` slot takes the
/// argument through its boxed entry instead ([`fn_value_admit`]),
/// whose test binds it as passed where the caller's ToString /
/// ToNumber would hand the body a value nobody passed.
fn any_into_scalar_param(
    checker: &mut Checker,
    ast: &Ast,
    site: Site,
    param_ty: &Type,
    arg_ty: &Type,
) -> bool {
    if matches!(param_ty, Type::String | Type::Number)
        && fn_value_admit(checker, ast, site, arg_ty, param_ty)
    {
        return true;
    }
    let callee = site.1;
    matches!(arg_ty, Type::Any)
        && matches!(
            param_ty,
            Type::Number | Type::String | Type::Boolean | Type::BigInt
        )
        && matches!(
            ast.get_expr(callee),
            crate::ast::Expr::Ident(_) | crate::ast::Expr::Member { .. }
        )
}

/// An `any` argument into a typed slot of a function value, through
/// that value's boxed entry (`any_struct_slot::admit`); a class
/// method's call has its own lanes.
fn fn_value_admit(
    checker: &mut Checker,
    ast: &Ast,
    (eid, callee, i, is_class_method): Site,
    arg_ty: &Type,
    param_ty: &Type,
) -> bool {
    !is_class_method && admit(checker, ast, eid, callee, i, arg_ty, param_ty).is_some()
}

/// An array of one function type into a parameter typed an array of
/// another that a binding would take (`useG(fs)`): one array under both
/// element types (`check::face_slots::record_array_flow`). The element
/// faces pair as a callback argument's do, so a value-returning
/// function fits a `=> void` element: a call through an element of
/// another face rides the boxed entry.
fn fn_array_into_fn_array_param(checker: &Checker, param_ty: &Type, arg_ty: &Type) -> bool {
    let tables = (
        &checker.class_structs,
        &checker.aliases,
        &checker.generic_alias_decls,
    );
    let (Type::Array(p), Type::Array(a)) = (param_ty, arg_ty) else {
        return false;
    };
    crate::check::face_slots::fn_arrays(param_ty, arg_ty)
        && (crate::check_assignable::is_assignable_to_resolved(
            param_ty, arg_ty, tables.0, tables.1, tables.2,
        ) || crate::check_type_of_call_callback_subtype::matches_resolved(
            p, a, tables.0, tables.1, tables.2,
        ))
}
