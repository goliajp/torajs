//! An array of a function element type a builtin makes: `map` /
//! `flatMap` and `Array.from` fill it with what their callback returns,
//! `concat` with its values, `with` with its value. A callback in the
//! return census, or a value of another face, hands the new array's
//! elements a function its element type does not spell, so the key
//! enters the census as a store into the array would enter it.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};
use crate::num_width::container_methods::stores;

use super::elems::{enter_store, key_of, record_array_flow, record_elem_store, strip_nullable};

/// The call of `callee` with `args`, typed `ty`.
pub(crate) fn record_made_array(
    checker: &mut Checker,
    ast: &Ast,
    callee: ExprId,
    args: &[ExprId],
    ty: &Type,
) {
    let Type::Array(elem) = strip_nullable(ty) else {
        return;
    };
    if key_of(elem).is_none() {
        return;
    }
    let Expr::Member { obj, name } = ast.get_expr(callee) else {
        return;
    };
    let from = matches!(ast.get_expr(*obj), Expr::Ident(n) if n == "Array");
    let callback = match name.as_str() {
        "from" if from => args.get(1),
        "map" | "flatMap" if !from => args.first(),
        "concat" if !from => {
            for &a in args {
                match checker.expr_types.get(&a).cloned() {
                    Some(t @ Type::Array(_)) => record_array_flow(checker, ty, &t),
                    Some(t) => record_elem_store(checker, ast, elem, (a, &t)),
                    None => {}
                }
            }
            return;
        }
        "with" if !from => {
            if let Some(s) = stores(name)
                && let Some(&v) = args[s.positions(args.len())].first()
                && let Some(t) = checker.expr_types.get(&v).cloned()
            {
                record_elem_store(checker, ast, elem, (v, &t));
            }
            return;
        }
        _ => None,
    };
    if let Some(&cb) = callback
        && returns_census(checker, ast, cb)
    {
        enter_store(checker, elem, &Type::Any);
    }
}

/// Does the callback `cb` (a closure, or a function by its name) belong
/// to the return census? A miss is remembered.
fn returns_census(checker: &mut Checker, ast: &Ast, cb: ExprId) -> bool {
    match ast.get_expr(cb) {
        Expr::Closure { fn_name, .. } => super::ret_read(checker, fn_name),
        Expr::Ident(g) => super::ret_read(checker, g),
        _ => false,
    }
}
