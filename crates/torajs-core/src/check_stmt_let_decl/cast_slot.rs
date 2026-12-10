//! Whether a binding's slot holds the `any` box its initializer asserts.

use std::collections::HashMap;

use crate::ast::{Ast, ExprId};
use crate::check::{Checker, Type};

use super::any_layout_slot;

/// A binding's type as [`cast_keeps_box`] reads it: the checker's, or
/// the slot the lowering parsed the binding's type to.
pub(crate) enum Face<'a> {
    Checked(&'a Type),
    Slot(&'a crate::ssa::Type),
}

/// Whether a binding of a layout type (an object type, a class, a
/// function type or an array) whose initializer asserts an `any` value
/// (`v as A` with `v: any`) holds the box. It always does: neither the
/// assertion nor an annotation converts anything (§14.3.1.2), so the
/// value may carry properties the layout does not name, be shared with
/// other holders, or be a callable that is no closure, and a copy into
/// the layout would lose the first and detach the second. The checker
/// types such a binding `any` and the lowering gives it an `any` slot
/// off this one answer, wherever the binding is declared and whether or
/// not the value is fresh.
pub(crate) fn cast_keeps_box(
    face: Face<'_>,
    init: ExprId,
    (ast, types): (&Ast, &HashMap<ExprId, Type>),
) -> bool {
    let layout = match face {
        Face::Checked(mut ty) => {
            while let Type::Nullable(inner, _) = ty {
                ty = inner;
            }
            matches!(
                ty,
                Type::Struct(_) | Type::ClassRef(_) | Type::Function(..) | Type::Array(_)
            )
        }
        Face::Slot(slot) => {
            use crate::ssa::Type as S;
            matches!(slot, S::Obj(_) | S::Arr(_) | S::Closure(_) | S::FnSig(_))
        }
    };
    layout && any_layout_slot::any_cast(init, ast, types)
}

/// [`cast_keeps_box`] for a binding the checker types `ty`.
pub(crate) fn checked_keeps_box(checker: &Checker, ast: &Ast, ty: &Type, init: ExprId) -> bool {
    cast_keeps_box(Face::Checked(ty), init, (ast, &checker.expr_types))
}

/// Answer whether the binding `name` (annotation `ann`, initializer
/// `init`), typed `ty` after widening and `declared` before it, holds an
/// `any` box, and register it with the checker's held-any tables: any
/// such binding marks the program as holding objects, and a module
/// top-level one is a held global.
pub(super) fn register(
    checker: &mut Checker,
    ast: &Ast,
    (name, ann, init): (&str, Option<&str>, ExprId),
    (ty, declared): (&Type, &Type),
) -> bool {
    let top = module_top(checker);
    let held_any = any_layout_slot::holds_any(
        (ty, declared),
        (ann, init),
        (ast, &checker.expr_types),
        (checker.cross_type_widened.contains(&init), top),
    );
    checker.held_any.objects |= held_any;
    if held_any && top {
        checker.held_any.globals.insert(name.to_string());
    }
    #[cfg(torajs_slot_census)]
    crate::slot_census::note_checked(checker, ast, (name, init), (ty, declared), held_any);
    held_any
}

/// Whether a declaration being checked sits in the module's top-level
/// scope. A function body checks under a fresh one-scope stack, so the
/// stack's depth alone cannot tell; every body entry (named function,
/// method, lifted closure, surviving arrow) pushes a capture frame,
/// which the module scope has none of.
pub(crate) fn module_top(checker: &Checker) -> bool {
    checker.scopes.len() == 1 && checker.toplevel_captures.is_empty()
}
