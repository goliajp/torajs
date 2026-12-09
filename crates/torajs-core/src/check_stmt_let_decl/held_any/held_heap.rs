//! Whether a receiver reads a held value of a heap type.

use super::face::heap_value;
use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

/// Whether `e` reads a held value of a heap type (`super::family`): a
/// binding that holds one, an element of an array binding whose literal
/// kept its `any` elements (`super::family::held_elem_of`), or an
/// assertion to such a type, which holds the box when it asserts an
/// `any` value.
pub(super) fn heap_base(c: &Checker, ast: &Ast, e: ExprId) -> bool {
    match ast.get_expr(e) {
        Expr::Ident(n) => holds_heap(c, n),
        Expr::Index { obj, .. } => super::family::held_elem_of(c, ast, *obj).is_some(),
        Expr::As { ty_ann, .. } => {
            let (al, gd) = (&c.aliases, &c.generic_alias_decls);
            crate::check_type_ann::resolve_type_ann_full(ty_ann, al, &[], gd)
                .is_some_and(|t| super::family::heap_family(heap_value(&t)))
        }
        _ => false,
    }
}

/// Whether `name` resolves to a binding of a heap type that holds an
/// `any` value (`super::family`).
fn holds_heap(c: &Checker, name: &str) -> bool {
    if !c.held_any.objects {
        return false;
    }
    let heap = |t: &Type| super::family::heap_family(heap_value(t));
    match c.scopes.iter().rev().find_map(|s| s.get(name)) {
        Some(info) => info.held_any && heap(&info.ty),
        None => c.held_any.globals.contains(name) && c.globals.get(name).is_some_and(heap),
    }
}

/// Whether `e` names an array binding that holds an `any` value: an
/// element read through it is typed `any`, and keeps the declared element
/// type for the TypeScript rules (`super::face`).
pub(super) fn held_array(c: &Checker, ast: &Ast, e: ExprId) -> bool {
    let Expr::Ident(name) = ast.get_expr(e) else {
        return false;
    };
    if !c.held_any.objects {
        return false;
    }
    let array = |t: &Type| match t {
        Type::Nullable(t, _) => matches!(**t, Type::Array(_)),
        t => matches!(t, Type::Array(_)),
    };
    match c.scopes.iter().rev().find_map(|s| s.get(name)) {
        Some(info) => info.held_any && array(&info.ty),
        None => c.held_any.globals.contains(name) && c.globals.get(name).is_some_and(array),
    }
}
