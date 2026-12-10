//! Whether a binding's slot holds the `any` box its initializer asserts.

use crate::ast::{Ast, ExprId};
use crate::check::{Checker, Type};

use super::any_layout_slot;

/// Answer whether the binding `name` (annotation `ann`, initializer
/// `init`), typed `ty` after widening and `declared` before it, holds an
/// `any` box, and register it with the checker's held-any tables: any
/// such binding marks the program as holding objects, and a top-level
/// one is a held global.
pub(super) fn register(
    checker: &mut Checker,
    ast: &Ast,
    (name, ann, init): (&str, Option<&str>, ExprId),
    (ty, declared): (&Type, &Type),
) -> bool {
    let held_any = any_layout_slot::holds_any(
        (ty, declared),
        (ann, init),
        (ast, &checker.expr_types),
        checker.cross_type_widened.contains(&init),
    );
    checker.held_any.objects |= held_any;
    if held_any && checker.scopes.len() == 1 {
        checker.held_any.globals.insert(name.to_string());
    }
    #[cfg(torajs_slot_census)]
    crate::slot_census::note_checked(checker, ast, (name, init), (ty, declared), held_any);
    held_any
}
