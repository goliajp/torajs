//! interim-shape-check: an `any` value written into a slot of a
//! single-family heap type (a `Map`, a `Date`, ...) is tested for the
//! type's cell tag and raises a TypeError on any other kind of value
//! (`ssa_lower_assign_slot_fit::interim_shape_check`). This answers
//! from the source which functions hold such a write, so their callers
//! check after the call. Delete it with the test, once the throw checks
//! after calls are settled from the lowered bodies.

use crate::ast::{Ast, ExprId, Stmt};
use crate::check::Type;
use std::collections::HashMap;

/// Whether the annotation `ann` names a single-family heap type the
/// lowering lays out as a cell of one tag (`ssa_lower_parse_type`'s
/// spellings), `Promise` only when `promise` says the slot tests one.
pub(crate) fn cell_ann(ast: &Ast, ann: &str, promise: bool) -> bool {
    let base = super::super::unalias(ast, ann);
    let head = base.split('<').next().unwrap_or(base).trim();
    match head {
        "Map" | "map" | "ReadonlyMap" | "Set" | "set" | "ReadonlySet" | "Date" | "date"
        | "RegExp" | "regex" | "WeakRef" | "weakref" | "WeakMap" | "weakmap" | "WeakSet"
        | "weakset" => true,
        crate::ast::type_ann::kw::SYMBOL | crate::ast::type_ann::kw::BIGINT => true,
        "Promise" => promise,
        _ => false,
    }
}

/// [`cell_ann`] for a checked type.
pub(crate) fn cell_ty(t: Option<&Type>, promise: bool) -> bool {
    match t {
        Some(Type::Nullable(t, _)) => cell_ty(Some(t), promise),
        Some(
            Type::Map(..)
            | Type::Set
            | Type::Date
            | Type::RegExp
            | Type::WeakRef
            | Type::WeakMap
            | Type::WeakSet
            | Type::Symbol
            | Type::BigInt,
        ) => true,
        Some(Type::Promise(_)) => promise,
        _ => false,
    }
}

/// Whether a call through a callee of the checked type `callee` hands
/// one of `args`, an `any` value, to a parameter of a single-family
/// heap type (a `Promise` parameter is not tested). The parameter's
/// kind is read off the callee's type; an argument's type is a lookup,
/// asked only for such a parameter.
pub(crate) fn passes_any_to_cell(
    expr_types: &HashMap<ExprId, Type>,
    callee: Option<&Type>,
    args: &[ExprId],
) -> bool {
    let Some(Type::Function(ps, _)) = callee else {
        return false;
    };
    (args.iter().zip(ps))
        .any(|(a, p)| cell_ty(Some(p), false) && expr_types.get(a) == Some(&Type::Any))
}

/// The checked type of the field `name` of a receiver of the object
/// type `recv`.
pub(crate) fn field_ty<'t>(recv: Option<&'t Type>, name: &str) -> Option<&'t Type> {
    match recv? {
        Type::Nullable(t, _) => field_ty(Some(t), name),
        Type::Struct(fields) => (fields.iter())
            .find(|(k, _)| k.as_wtf8().as_bytes() == name.as_bytes())
            .map(|(_, t)| t),
        _ => None,
    }
}

/// Whether a function returning `ret` returns an `any` value into a
/// single-family heap return type (a `Promise` return is not tested),
/// or an object literal with an `any` member such a slot tests.
pub(crate) fn returns_any_into_cell(
    ast: &Ast,
    ret: Option<&str>,
    body: &[Stmt],
    expr_types: &HashMap<ExprId, Type>,
) -> bool {
    let Some(ret) = ret else {
        return false;
    };
    // the annotation lookup scans the declarations: only an `any` return asks it
    let mut cell: Option<bool> = None;
    let mut hit = false;
    crate::ast::walk_stmts(body, &mut |s| {
        if let Stmt::Return(Some(e)) = s {
            hit |= (any_under_as(ast, expr_types, *e)
                && *cell.get_or_insert_with(|| cell_ann(ast, ret, false)))
                || (super::lit_has_any_member(ast, expr_types, *e)
                    && super::lit_member_meets(ast, expr_types, ret, *e, super::Leaf::Cell));
        }
    });
    hit
}

/// Whether `e` is an `any` value, under any assertions: `v as T` hands
/// on `v`'s bits, so the lowering still holds an `any` value there.
fn any_under_as(ast: &Ast, expr_types: &HashMap<ExprId, Type>, e: ExprId) -> bool {
    expr_types.get(&e) == Some(&Type::Any)
        || matches!(ast.get_expr(e), crate::ast::Expr::As { expr, .. }
            if any_under_as(ast, expr_types, *expr))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_annotation_is_read_through_aliases_and_nullish_spellings() {
        let src = "type M = Map<string, number>; type P = Promise<number>; type O = { a: number };";
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let ast = crate::parser::parse(src, &tokens).expect("parse");
        for ann in [
            "Map<string, number>",
            "ReadonlyMap<string, number>",
            "ReadonlySet<number>",
        ] {
            assert!(cell_ann(&ast, ann, false), "{ann}");
        }
        assert!(cell_ann(&ast, "M", false));
        assert!(cell_ann(&ast, "__null(Date)", false));
        assert!(cell_ann(&ast, "symbol", false) && cell_ann(&ast, "bigint", false));
        assert!(!cell_ann(&ast, "P", false) && cell_ann(&ast, "P", true));
        assert!(!cell_ann(&ast, "O", true) && !cell_ann(&ast, "string", true));
    }

    #[test]
    fn passes_any_to_cell_asks_the_parameter_kind_then_the_argument() {
        let f = |ps: Vec<Type>| Type::Function(ps, Box::new(Type::Number));
        let (a, n) = (ExprId(0), ExprId(1));
        let types: HashMap<ExprId, Type> =
            [(a, Type::Any), (n, Type::Number)].into_iter().collect();
        assert!(passes_any_to_cell(&types, Some(&f(vec![Type::Date])), &[a]));
        assert!(passes_any_to_cell(
            &types,
            Some(&f(vec![Type::Number, Type::Set])),
            &[n, a]
        ));
        assert!(!passes_any_to_cell(
            &types,
            Some(&f(vec![Type::Date])),
            &[n]
        ));
        assert!(!passes_any_to_cell(
            &types,
            Some(&f(vec![Type::String])),
            &[a]
        ));
        let promise = Type::Promise(Box::new(Type::Number));
        assert!(!passes_any_to_cell(&types, Some(&f(vec![promise])), &[a]));
        assert!(!passes_any_to_cell(&types, Some(&Type::Any), &[a]));
        assert!(!passes_any_to_cell(&types, None, &[a]));
    }

    #[test]
    fn a_cell_type_tests_a_promise_only_where_asked() {
        let p = Type::Promise(Box::new(Type::Number));
        assert!(!cell_ty(Some(&p), false) && cell_ty(Some(&p), true));
        assert!(cell_ty(Some(&Type::Date), false));
        assert!(!cell_ty(Some(&Type::Any), true) && !cell_ty(None, true));
    }
}
