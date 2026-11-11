//! A conditional expression in a declared position.
//!
//! `const r: Shape | undefined = c ? undefined : new Sq()` is legal:
//! the conditional's type is the union of its branch types, and each
//! fits the declared one. The branch join alone (`unify_ternary`) has
//! no declared type to aim at, so an `undefined` arm against an object,
//! or two classes with no common ancestor, join to `any` — and a box is
//! not the pointer an object-typed slot reads. Under an object type (a
//! class, an interface or another object type, nullable or not) whose
//! every branch fits, the conditional takes the declared type instead:
//! the lowering stores each arm's pointer as it is (an `undefined` arm
//! as the slot's undefined cell), and every class instance let in is
//! noted like one assigned there directly. An array type takes the
//! same join (`return n > 0 ? [n] : undefined` under `number[] |
//! undefined`): boxed, the `undefined` arm had no array to decode to.
//!
//! A function against `undefined` already joins to the function or
//! undefined (`unify_ternary`), declared position or not. A function
//! slot (`F | undefined`) keeps that join only when the function arm's
//! face is `F` itself: `return b ? f : undefined` from a function
//! declared to return `F | undefined` hands back the function, whose
//! calls keep their typed lane. An arm of another face (an `any`
//! parameter or return, an arm the callback admit widens) turns the
//! join back into `any`, where every call through the slot takes the
//! boxed entry.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, DiagPush, Type};

/// `to` when `value` is a conditional whose branches joined to `any`,
/// or to a function or undefined, and each fits the object or function
/// type `to`; `any` for a function-or-undefined join under a function
/// slot of another face; otherwise `value_ty`.
pub(super) fn declared_join(
    checker: &mut Checker,
    ast: &Ast,
    to: &Type,
    value: ExprId,
    value_ty: Type,
) -> Type {
    let fn_join = matches!(&value_ty, Type::Nullable(f, _) if matches!(**f, Type::Function(..)));
    if value_ty != Type::Any && !fn_join {
        return value_ty;
    }
    let Expr::Ternary {
        then_branch,
        else_branch,
        ..
    } = ast.get_expr(value)
    else {
        return value_ty;
    };
    let (then_branch, else_branch) = (*then_branch, *else_branch);
    // a generator's iterator against its twin's: the two are siblings,
    // so the join stays `any`; an iterator-class slot is asked to be
    // `any` (`check_assign_target::twin_field`), any other slot holds
    // the `any` only when each operand fits it as the ordinary rule
    // takes that operand alone
    if crate::check_assign_target::twin_field::twin_join(&checker.expr_types, ast, value) {
        twin_operands_fit(checker, ast, to, value);
        return value_ty;
    }
    let (nullable, inner) = match to {
        Type::Nullable(t, _) => (true, &**t),
        t => (false, t),
    };
    let fn_slot = matches!(inner, Type::Function(..));
    let arr_slot = matches!(inner, Type::Array(_));
    if !fn_slot && !arr_slot && !matches!(inner, Type::Struct(_) | Type::ClassRef(_)) {
        return value_ty;
    }
    for b in [then_branch, else_branch] {
        let Some(bt) = checker.expr_types.get(&b).cloned() else {
            return value_ty;
        };
        let bt = super::in_declared_order(checker, ast, to, b, bt);
        let fits = match (&bt, inner) {
            (Type::Undefined | Type::Null, _) => nullable,
            (Type::Any | Type::Never, _) => false,
            // a function slot is called by its own face: a function of
            // another face (an `any` parameter or return, an arm the
            // callback admit widens) stays on the boxed join, where
            // every call through the slot takes the boxed entry
            (_, Type::Function(..)) => bt == *inner,
            // an array slot reads its elements in its own layout: an
            // array of the element type itself is laid out that way, and
            // so is one of functions the slot's element takes, each a
            // closure cell called through its own entry, as a direct
            // `return [(x) => x]` hands it back
            (_, Type::Array(want)) => {
                bt == *inner
                    || matches!((&bt, &**want), (Type::Array(have), Type::Function(..))
                        if matches!(**have, Type::Function(..)))
                        && crate::check_assignable::is_assignable_to_resolved(
                            to,
                            &bt,
                            &checker.class_structs,
                            &checker.aliases,
                            &checker.generic_alias_decls,
                        )
            }
            // a class slot reads its own offsets: only an instance of
            // the class or of one below it is laid out that way, as a
            // direct initializer is held to
            (Type::ClassRef(c), Type::ClassRef(want)) => {
                if c != want && !checker.is_descendant_of(ast, c, want) {
                    checker.errors.push_err(format!(
                        "type mismatch on conditional branch: declared {to:?}, branch has {bt:?}"
                    ));
                    return value_ty;
                }
                true
            }
            _ => crate::check_assignable::is_assignable_to_resolved(
                to,
                &bt,
                &checker.class_structs,
                &checker.aliases,
                &checker.generic_alias_decls,
            ),
        };
        if !fits {
            if fn_join && fn_slot && nullable {
                checker.expr_types.insert(value, Type::Any);
                return Type::Any;
            }
            return value_ty;
        }
    }
    checker.expr_types.insert(value, to.clone());
    to.clone()
}

/// Refuse a conditional choosing between a generator's iterator and its
/// twin's whose result operand the declared slot `to` would not take on its
/// own: a class the program wrote keeps its type, so an `any` argument
/// to one of the calls does not let in what the same call with a
/// typed argument is refused for. An iterator-class slot is asked to
/// be retyped instead (`check_assign_target::twin_field`).
fn twin_operands_fit(checker: &mut Checker, ast: &Ast, to: &Type, value: ExprId) {
    let inner = match to {
        Type::Nullable(t, _) => &**t,
        t => t,
    };
    if let Type::ClassRef(c) = inner
        && ast.generator_factory_classes.values().any(|g| g == c)
    {
        return;
    }
    let mut operands = Vec::new();
    crate::check_assign_target::twin_field::result_operands(ast, value, &mut operands);
    for b in operands {
        let Some(bt) = checker.expr_types.get(&b).cloned() else {
            continue;
        };
        if matches!(bt, Type::Any) {
            continue;
        }
        if !crate::check_assignable::is_assignable_to_resolved(
            to,
            &bt,
            &checker.class_structs,
            &checker.aliases,
            &checker.generic_alias_decls,
        ) {
            checker.errors.push_err(format!(
                "type mismatch on conditional branch: declared {to:?}, branch has {bt:?}"
            ));
            return;
        }
    }
}
