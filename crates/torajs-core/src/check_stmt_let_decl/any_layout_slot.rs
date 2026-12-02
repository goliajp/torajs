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
//! the typed layout its annotation gives it. An array of one of the
//! heap types (`super::held_any::family::held_elem_array`) keeps it for
//! the same reason: its slot would read the box as the type's pointer.

use super::held_any::family::{held_elem_array, held_elem_layout};
use crate::ast::type_ann::marker;
use crate::ast::{Ast, Expr, ExprId};
use crate::check::Type as T;
use crate::ssa::Type;
use std::collections::HashMap;

/// Whether `lit` is an array literal with an element of unknown type:
/// one typed `any` (an `any` value, or an `as` cast of one), or a
/// spread of an `any` / `any[]` source.
pub(crate) fn has_dynamic_elem(lit: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> bool {
    dynamic_elem(lit, (ast, types), false)
}

/// [`has_dynamic_elem`] for a literal of promise elements (`promise`):
/// an element that can only make a promise is not unknown, whatever the
/// checker typed it (`super::any_promise_slot::makes_promise`), as for
/// a promise binding.
fn dynamic_elem(lit: ExprId, (ast, types): (&Ast, &HashMap<ExprId, T>), promise: bool) -> bool {
    let Expr::Array(els) = ast.get_expr(lit) else {
        return false;
    };
    let any_arr = T::Array(Box::new(T::Any));
    els.iter().any(|&el| match ast.get_expr(el) {
        Expr::Spread { expr } => {
            matches!(types.get(expr), Some(t) if *t == T::Any || *t == any_arr)
        }
        _ => {
            types.get(&el) == Some(&T::Any)
                && !(promise && super::any_promise_slot::makes_promise(el, ast))
        }
    })
}

/// Whether the array literal `lit` written where `ann` is expected keeps
/// its `any[]`: `ann` is a [`held_elem_array`] and `lit` has an element
/// of unknown type.
pub(crate) fn held_elem_literal(
    ann: &T,
    lit: ExprId,
    ast: &Ast,
    types: &HashMap<ExprId, T>,
) -> bool {
    let promise = matches!(ann, T::Array(el) if matches!(**el, T::Promise(_)));
    held_elem_array(ann) && dynamic_elem(lit, (ast, types), promise)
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
/// struct layout or of a heap type ([`held_elem_array`]) — whose
/// initializer has an `any` element, or which a later assignment
/// widened (`widened`); `None` keeps the annotation.
fn checker_face(
    ann: &T,
    init: ExprId,
    ast: &Ast,
    types: &HashMap<ExprId, T>,
    widened: bool,
) -> Option<T> {
    ((held_elem_array(ann) && widened) || held_elem_literal(ann, init, ast, types))
        .then(|| T::Array(Box::new(T::Any)))
}

/// Whether `init` is `v as T` with `v: any`.
fn any_cast(init: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> bool {
    matches!(ast.get_expr(init), Expr::As { expr, .. } if types.get(expr) == Some(&T::Any))
}

/// Whether `init` reads a value held as `any` — a binding, a property,
/// an element, a conditional of them, the settled value an `await`
/// reads — rather than producing one ([`any_call`] takes a call).
pub(super) fn any_read(init: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> bool {
    types.get(&init) == Some(&T::Any)
        && match ast.get_expr(init) {
            Expr::Ident(_) | Expr::UndefSlot(_) | Expr::Index { .. } | Expr::Ternary { .. } => true,
            Expr::Member { obj, .. } => {
                ast.await_value_reads.contains(&init)
                    || !matches!(ast.get_expr(*obj), Expr::Call { .. })
            }
            _ => false,
        }
}

/// Whether `init` is `v as A[]` with `v: any`.
pub(crate) fn any_arr_cast(init: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> bool {
    matches!(ast.get_expr(init), Expr::As { expr, .. } if types.get(expr) == Some(&T::Any))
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
    if super::held_any::family::heap_family(inner) {
        let promise = matches!(inner, T::Promise(_));
        return heap_held(promise, (ann, init), (ast, types), widened);
    }
    matches!(
        inner,
        T::Struct(_) | T::ClassRef(_) | T::Function(..) | T::Array(_)
    ) && held_read(ann, init, (ast, types), widened)
}

/// [`held_read`] for a binding of a heap type (`super::held_any::family`),
/// or an initializer asserting an `any` value to one, which holds the box
/// (`Checker::held_cast`); a promise one asks `super::any_promise_slot::holds`,
/// which keeps a promise slot for an initializer that can only make a
/// promise.
fn heap_held(
    promise: bool,
    (ann, init): (Option<&str>, ExprId),
    (ast, types): (&Ast, &HashMap<ExprId, T>),
    widened: bool,
) -> bool {
    let cast = any_cast(init, ast, types);
    if !promise {
        return cast || held_read(ann, init, (ast, types), widened);
    }
    let read = cast || held_read(ann, init, (ast, types), false);
    super::any_promise_slot::holds(ann, init, (ast, types), (read, widened))
}

/// [`any_read`] or [`any_call`] into an annotated binding, or an `any`
/// value assigned to it later (`widened`): the binding holds the box
/// (`super::held_any`), which the checker and the lowering both read off
/// this one spelling. The annotation converts nothing (§14.3.1.2,
/// §13.15.2), so an instance of another class, or an object that is no
/// instance at all, is held as it is in a binding annotated with a
/// class too, and its members are read by name. A class a desugar pass
/// declares (a generator's own object) is the exception: its binding
/// only ever holds an instance of it
/// ([`crate::ast::type_ann::scan::compiler_spelled`]).
fn held_read(
    ann: Option<&str>,
    init: ExprId,
    (ast, types): (&Ast, &HashMap<ExprId, T>),
    widened: bool,
) -> bool {
    let Some(ann) = ann else { return false };
    let base = crate::ast::type_ann::nullish::strip_nullish(ann).trim();
    let compiler_made = crate::ast::type_ann::scan::compiler_spelled(base)
        && !marker::is_inlobj(base)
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

/// Whether `init` is a call answering an `any` value: a function
/// returning `any` hands its value back as it is, and so do
/// `JSON.parse` and `Object.fromEntries`, whose answer is a fresh plain
/// object (or whatever the text holds) that no annotation converts — a
/// class annotation makes no instance of it, an object type neither
/// drops nor reorders its properties.
fn any_call(init: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> bool {
    matches!(ast.get_expr(init), Expr::Call { .. }) && types.get(&init) == Some(&T::Any)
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
    if super::held_any::family::heap_slot(slot) {
        let promise = *slot == Type::Promise;
        return heap_held(promise, (ann, init), (ast, types), widened).then_some(Type::Any);
    }
    if let Some(t) = super::any_scalar_slot::value_repr(slot, widened) {
        return Some(t);
    }
    let Type::Arr(id) = slot else { return None };
    if any_arr_cast(init, ast, types) || held_read(ann, init, (ast, types), widened) {
        return Some(Type::Any);
    }
    let elem = &arr_layouts[id.0 as usize];
    let promise = *elem == Type::Promise;
    (held_elem_layout(elem) && (widened || dynamic_elem(init, (ast, types), promise)))
        .then(|| Type::Arr(crate::ssa_lower::intern_arr_layout(arr_layouts, Type::Any)))
}
