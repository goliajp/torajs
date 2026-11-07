//! The type of `lhs ?? rhs` over an lhs the checker types non-nullable.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};
use crate::ssa_lower_nullable_guard::spells_undef_with_generic_cell;

mod cell_source;

/// §13.4.2 picks one side and the result is their union. A scalar or
/// string lhs the checker types non-nullable holds no `undefined`, so
/// the rhs is dead and the result is the lhs's type. A pointer-shaped
/// lhs can still hold its slot's undefined cell at run time (an
/// assertion out of `any`, an index read past the end), so the rhs is
/// live: an rhs of the same type, `null` / `undefined`, or one that
/// takes the lhs's type from it (`xs ?? []`, `cfg ?? {}`, `m ?? new
/// Map()`) shares the lhs's slot; two classes meet at their nearest
/// common ancestor. Any other union has no name in this lattice: it is
/// `any`, the join the lowering boxes both sides into, when the lhs
/// may hold the cell, and the lhs's type otherwise, its rhs dead.
pub(super) fn join(
    checker: &mut Checker,
    ast: &Ast,
    (lhs, lhs_ty): (ExprId, &Type),
    (rhs, rhs_ty): (ExprId, &Type),
) -> Type {
    if !spells_undef_with_generic_cell(lhs_ty)
        || rhs_ty == lhs_ty
        || matches!(rhs_ty, Type::Null | Type::Undefined)
    {
        return lhs_ty.clone();
    }
    if matches!(rhs_ty, Type::Nullable(inner, _) if **inner == *lhs_ty) {
        return rhs_ty.clone();
    }
    if let Some(joined) = crate::check_type_compare::class_join(ast, lhs_ty, rhs_ty) {
        return joined;
    }
    if takes_lhs_type(checker, ast, lhs_ty, rhs, rhs_ty)
        || !cell_source::may_hold_cell(checker, ast, lhs)
    {
        return lhs_ty.clone();
    }
    Type::Any
}

/// Whether the rhs, typed from the lhs's type `to` as a declaration of
/// that type types its initializer, is a value of exactly that type:
/// an empty array literal, a `new Map()` (or one spelling the lhs's
/// entry types), or an object literal (or an array of them) spelling
/// the type's fields in another order or leaving optional ones out. The
/// literal records the type, which the lowering builds it in. A literal
/// of other fields, or an array literal of another element type, keeps
/// its own type.
fn takes_lhs_type(checker: &mut Checker, ast: &Ast, to: &Type, rhs: ExprId, rhs_ty: &Type) -> bool {
    match ast.get_expr(rhs) {
        Expr::Array(els) if els.is_empty() && matches!(to, Type::Array(_)) => {
            crate::check_stmt_let_decl::apply_contextual_array_ann_store(checker, ast, rhs, to);
            return true;
        }
        Expr::New {
            class_name,
            args,
            type_args,
        } if class_name == "Map" && matches!(to, Type::Map(..)) => {
            // `new Map()` takes its entry types from the lhs; spelled
            // ones (`new Map<K, V>(...)`) have to be the lhs's own
            let ty = crate::check_stmt_let_decl::fresh_map::map_ty_from_type_args(
                checker,
                ast,
                rhs,
                rhs_ty.clone(),
            );
            let fits = if type_args.is_empty() {
                args.is_empty()
            } else {
                ty == *to
            };
            if fits {
                checker.expr_types.insert(rhs, to.clone());
            }
            return fits;
        }
        _ => {}
    }
    crate::check_assignable::in_declared_order(checker, ast, to, rhs, rhs_ty.clone()) == *to
}
