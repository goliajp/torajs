//! An `any` element in a struct-array literal.
//!
//! `const xs: A[] = [{ … }, v]` with `v: any` is a legal program whose
//! annotation has no runtime meaning: `v` is whatever it holds — a
//! dynamic object, a struct of another layout, a number. A struct
//! array reads every element at the declared field offsets, so the box
//! stored there read a dynamic object's header as fields (garbage, or
//! exit 139). Copying the fields out would cut the element off from
//! `v`, and the two must stay one object, as they are in JS.
//!
//! So a literal with an element whose type is unknown keeps the `any[]`
//! type its inference gave it — in the checker and in the lowering
//! alike — and so does a binding declared with it, or a mutable one a
//! later assignment hands such a literal (`crate::let_widen`). Element
//! reads go through the dynamic lane, which answers per the value's
//! real shape; a call passing an element to an `A` parameter takes the
//! any lane into the callee. The decision is per element: a literal
//! whose elements are all typed — even of different struct shapes
//! (optional fields, another field order, a subclass first) — keeps
//! the typed layout its annotation gives it.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::Type as T;
use crate::ssa::Type;
use std::collections::HashMap;

/// Whether `lit` is an array literal with an element of unknown type:
/// one typed `any` (an `any` value, or an `as` cast of one), or a
/// spread of an `any` / `any[]` source.
pub(crate) fn has_dynamic_elem(lit: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> bool {
    let Expr::Array(els) = ast.get_expr(lit) else {
        return false;
    };
    let any_arr = T::Array(Box::new(T::Any));
    els.iter().any(|&el| match ast.get_expr(el) {
        Expr::Spread { expr } => {
            matches!(types.get(expr), Some(t) if *t == T::Any || *t == any_arr)
        }
        _ => types.get(&el) == Some(&T::Any),
    })
}

/// Whether `ann` is an array of a struct layout.
pub(crate) fn struct_elem_array(ann: &T) -> bool {
    matches!(ann, T::Array(el) if matches!(**el, T::Struct(_) | T::ClassRef(_)))
}

/// The checker type of a binding declared `ann`: the answer of
/// `any_scalar_slot::checker_face` or [`checker_face`], or the
/// annotation itself.
pub(crate) fn declared_face(checker: &crate::check::Checker, ast: &Ast, init: ExprId, ann: T) -> T {
    let widened = checker.cross_type_widened.contains(&init);
    super::any_scalar_slot::checker_face(&ann, widened)
        .or_else(|| {
            super::any_promise_slot::checker_face(&ann, (init, ast), &checker.expr_types, widened)
        })
        .or_else(|| checker_face(&ann, init, ast, &checker.expr_types, widened))
        .unwrap_or(ann)
}

/// The checker type of a binding annotated `ann` — an array of a
/// struct layout — whose initializer has an `any` element, or which
/// a later assignment widened (`widened`); `None` keeps the annotation.
fn checker_face(
    ann: &T,
    init: ExprId,
    ast: &Ast,
    types: &HashMap<ExprId, T>,
    widened: bool,
) -> Option<T> {
    (struct_elem_array(ann) && (widened || has_dynamic_elem(init, ast, types)))
        .then(|| T::Array(Box::new(T::Any)))
}

/// Whether `init` is `v as T` with `v: any`.
fn any_cast(init: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> bool {
    matches!(ast.get_expr(init), Expr::As { expr, .. } if types.get(expr) == Some(&T::Any))
}

/// Whether `init` reads a value held as `any` — a binding, a property,
/// an element, a conditional of them, the settled value an `await`
/// reads — rather than producing one: a call is left out, since the
/// typed `JSON.parse` / `Object.fromEntries` lanes decode theirs into
/// the declared layout.
pub(super) fn any_read(init: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> bool {
    types.get(&init) == Some(&T::Any)
        && match ast.get_expr(init) {
            Expr::Ident(_) | Expr::Index { .. } | Expr::Ternary { .. } => true,
            Expr::Member { obj, .. } => {
                ast.await_value_reads.contains(&init)
                    || !matches!(ast.get_expr(*obj), Expr::Call { .. })
            }
            _ => false,
        }
}

/// Whether `init` is `v as A[]` with `v: any` and `v` no call whose
/// typed lane decodes into the asserted layout ([`decoder_call`]).
pub(crate) fn any_arr_cast(init: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> bool {
    matches!(ast.get_expr(init), Expr::As { expr, .. }
        if types.get(expr) == Some(&T::Any) && !decoder_call(ast, *expr))
}

/// The checker type of a binding of struct, function or array type
/// `ty` whose initializer is `v as A` with `v: any`: the cast keeps the
/// box (an `as` converts nothing; a function slot may hold a callable
/// that is no closure, a Proxy or a class object, an array slot
/// `undefined` or an object that is no array), so the binding is
/// `any`, with or without an annotation, as the lowering binds it —
/// `None` keeps `ty`.
pub(crate) fn cast_face(ty: &T, init: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> Option<T> {
    let held = match ty {
        T::Struct(_) | T::ClassRef(_) | T::Function(..) => any_cast(init, ast, types),
        T::Array(_) => any_arr_cast(init, ast, types),
        _ => false,
    };
    held.then_some(T::Any)
}

/// Whether a binding of checker type `ty` (an object type, a class, a
/// function type or an array) annotated `ann` holds the `any` value
/// `init` reads, or one a later assignment stores into it (`widened`)
/// (`super::held_any`). An array annotation converts nothing either: the
/// value may be no array at all, and a typed or boxed-element layout
/// could only hold one that is. So does a binding an array assertion
/// out of `any` made `any` ([`cast_face`]): a function body reads the
/// top-level one as a global declared with the asserted type.
pub(crate) fn holds_any(
    ty: &T,
    (ann, init): (Option<&str>, ExprId),
    ast: &Ast,
    types: &HashMap<ExprId, T>,
    widened: bool,
) -> bool {
    if *ty == T::Any {
        return any_arr_cast(init, ast, types) && matches!(types.get(&init), Some(T::Array(_)));
    }
    let inner = match ty {
        T::Nullable(t, _) => t,
        t => t,
    };
    matches!(
        inner,
        T::Struct(_) | T::ClassRef(_) | T::Function(..) | T::Array(_)
    ) && held_read(ann, init, (ast, types), widened)
}

/// [`any_read`] or [`any_call`] into an annotated binding, or an `any`
/// value assigned to it later (`widened`): the binding holds the box
/// (`super::held_any`), which the checker and the lowering both read off
/// this one spelling. The annotation converts nothing (§14.3.1.2,
/// §13.15.2), so an instance of another class, or an object that is no
/// instance at all, is held as it is in a binding annotated with a
/// class too, and its members are read by name. A `__`-named type other
/// than an object type literal or a function type is one a desugar pass
/// wrote (a generator's own object), whose binding only ever holds an
/// instance of it.
fn held_read(
    ann: Option<&str>,
    init: ExprId,
    (ast, types): (&Ast, &HashMap<ExprId, T>),
    widened: bool,
) -> bool {
    let Some(ann) = ann else { return false };
    let base = crate::check_type_ann::strip_nullish(ann).trim();
    let compiler_made = base.starts_with("__")
        && !base.starts_with("__inlobj(")
        && !crate::ast::is_fn_like_ann(base);
    !compiler_made
        && (widened
            || any_read(init, ast, types)
            || any_call(init, ast, types)
            || any_objlit(init, ast, types))
}

/// Whether `init` is an object literal the checker typed `any`: one
/// with a member no struct layout expresses — a `__proto__: v`
/// [[Prototype]] set (§B.3.1), a computed key, a spread of an `any`
/// value. It builds a dynamic object, and the annotation converts
/// nothing (§14.3.1.2): copying its fields into the declared layout
/// dropped the prototype and every property the type does not name.
fn any_objlit(init: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> bool {
    matches!(ast.get_expr(init), Expr::ObjectLit { .. }) && types.get(&init) == Some(&T::Any)
}

/// Whether `init` is a call answering an `any` value other than the two
/// whose typed lanes decode into the declared layout ([`decoder_call`]):
/// a function returning `any` hands its value back as it is.
fn any_call(init: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> bool {
    matches!(ast.get_expr(init), Expr::Call { .. })
        && types.get(&init) == Some(&T::Any)
        && !decoder_call(ast, init)
}

/// Whether `e` calls `JSON.parse` or `Object.fromEntries`, whose typed
/// lanes decode into an object binding's declared layout.
pub(crate) fn decoder_call(ast: &Ast, e: ExprId) -> bool {
    let Expr::Call { callee, .. } = ast.get_expr(e) else {
        return false;
    };
    let Expr::Member { obj, name } = ast.get_expr(*callee) else {
        return false;
    };
    matches!(
        (ast.get_expr(*obj), name.as_str()),
        (Expr::Ident(ns), "parse") if ns == "JSON"
    ) || matches!(
        (ast.get_expr(*obj), name.as_str()),
        (Expr::Ident(ns), "fromEntries") if ns == "Object"
    )
}

/// The lowering mirror of [`checker_face`], [`cast_face`],
/// [`holds_any`] and `any_scalar_slot::checker_face`: the SSA type a binding annotated `ann`, which parsed
/// to `slot`, takes for `init` — `None` keeps the annotation's layout.
pub(crate) fn value_repr(
    slot: &Type,
    (ann, init): (Option<&str>, ExprId),
    ast: &Ast,
    types: &HashMap<ExprId, T>,
    widened: bool,
    arr_layouts: &mut crate::ssa::ArrLayouts,
) -> Option<Type> {
    if matches!(slot, Type::Obj(_) | Type::Closure(_) | Type::FnSig(_))
        && (any_cast(init, ast, types) || held_read(ann, init, (ast, types), widened))
    {
        return Some(Type::Any);
    }
    if let Some(t) = super::any_scalar_slot::value_repr(slot, widened) {
        return Some(t);
    }
    let Type::Arr(id) = slot else { return None };
    if any_arr_cast(init, ast, types) || held_read(ann, init, (ast, types), widened) {
        return Some(Type::Any);
    }
    (matches!(arr_layouts[id.0 as usize], Type::Obj(_))
        && (widened || has_dynamic_elem(init, ast, types)))
    .then(|| Type::Arr(crate::ssa_lower::intern_arr_layout(arr_layouts, Type::Any)))
}
