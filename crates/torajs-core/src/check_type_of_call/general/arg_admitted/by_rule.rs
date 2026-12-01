//! The admissions an argument earns by a whole assignability rule: a
//! callback by the callback-subtype rule, an object into a class
//! parameter by the struct rule. Moved out of [`super`].

use crate::check::{Checker, Type};

/// A callback into a function parameter, by the callback-subtype rule.
pub(super) fn callback_admitted(checker: &Checker, param_ty: &Type, arg_ty: &Type) -> bool {
    // S133 callback Function subtype carve-out extracted
    // to [`crate::check_type_of_call_callback_subtype`]
    // (chunk 307).
    // The resolving flavor: this site has the class tables, and a
    // `ClassRef` inside the callback's parameter list is below the
    // reach of the top-level resolve above.
    if crate::check_type_of_call_callback_subtype::matches_resolved(
        param_ty,
        arg_ty,
        &checker.class_structs,
        &checker.aliases,
        &checker.generic_alias_decls,
    ) {
        return true;
    }
    // an optional or nullable callback slot takes every callback its
    // function face takes (a value-returning arrow into `f?: () => void`)
    let Type::Nullable(inner, _) = param_ty else {
        return false;
    };
    crate::check_type_of_call_callback_subtype::matches_resolved(
        inner,
        arg_ty,
        &checker.class_structs,
        &checker.aliases,
        &checker.generic_alias_decls,
    )
}

/// An object holding a class parameter's fields in another order than
/// the class lays them out (the struct rule then finds each by name and
/// notes the object behind the class), both types as the call wrote
/// them.
pub(super) fn reordered_into_class_param(
    checker: &Checker,
    base_this: bool,
    (to, from): (&Type, &Type),
) -> bool {
    !base_this
        && crate::check_assignable::class_crossing::declared_leaf(to)
        && crate::check_assignable::class_crossing::object_leaf(from)
        && crate::check_assignable::is_assignable_to_resolved(
            to,
            from,
            &checker.class_structs,
            &checker.aliases,
            &checker.generic_alias_decls,
        )
}

/// An array of one function type into a parameter typed an array of
/// another that a binding would take (`useG(fs)`): one array under both
/// element types (`check::face_slots::record_array_flow`). The element
/// faces pair as a callback argument's do, so a value-returning
/// function fits a `=> void` element: a call through an element of
/// another face rides the boxed entry.
pub(super) fn fn_array_into_fn_array_param(
    checker: &Checker,
    param_ty: &Type,
    arg_ty: &Type,
) -> bool {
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
