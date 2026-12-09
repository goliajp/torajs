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
//! heap types keeps it for the same reason: its slot would read the box
//! as the type's pointer. A binding a nested literal initializes holds
//! its rows as `any`, and an outer `| null` changes none of this
//! (`super::held_any::store`).

use super::held_any::store::{
    Hold, Slot, SsaSlot, binding_layer, held, held_repr, held_ty, note, store_hold,
};
use crate::ast::type_ann::marker;
use crate::ast::{Ast, Expr, ExprId};
use crate::check::Type as T;
use crate::ssa::Type;
use std::collections::HashMap;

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

/// The checker type of a binding annotated `ann` whose initializer
/// hands it a value whose kind nothing proved some arrays down
/// ([`store_hold`]), or which a later assignment widened (`widened`):
/// its elements `any` ([`binding_layer`]). `None` keeps the annotation.
fn checker_face(
    ann: &T,
    init: ExprId,
    ast: &Ast,
    types: &HashMap<ExprId, T>,
    widened: bool,
) -> Option<T> {
    let mut hold = store_hold(&ann, init, ast, types);
    if widened && (&ann).elem().is_some_and(|e| held(&e)) {
        hold = hold.join(Hold::Elems(1));
    }
    if let Hold::Elems(_) = hold {
        note("binding", (init, hold), ast, types);
    }
    binding_layer(hold).map(|n| held_ty(ann, n))
}

/// Whether `init` is `v as T` with `v: any`, whatever `T` is.
pub(crate) fn any_cast(init: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> bool {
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

/// The checker type of a binding of struct, function or array type
/// `ty` whose initializer is `v as A` with `v: any`: the cast keeps the
/// box (an `as` converts nothing; a function slot may hold a callable
/// that is no closure, a Proxy or a class object, an array slot
/// `undefined` or an object that is no array), so the binding is
/// `any`, with or without an annotation, as the lowering binds it —
/// `None` keeps `ty`.
pub(crate) fn cast_face(ty: &T, init: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> Option<T> {
    let held = match ty {
        T::Struct(_) | T::ClassRef(_) | T::Function(..) | T::Array(_) => any_cast(init, ast, types),
        _ => false,
    };
    held.then_some(T::Any)
}

/// Whether a binding of checker type `ty` (an object type, a class, a
/// function type or an array) annotated `ann` holds the `any` value
/// `init` reads, or one a later assignment stores into it (`widened`)
/// (`super::held_any`). An array annotation converts nothing either: the
/// value may be no array at all, and a typed or boxed-element layout
/// could only hold one that is. So does a binding [`cast_face`] made
/// `any`, since a function body reads the top-level one as a global of
/// another type: unannotated, of the asserted type, so only an array
/// assertion counts; annotated, of `declared`, the type the annotation
/// gave before [`cast_face`], so any assertion of an `any` value to a
/// binding the lowering holds as `any` ([`value_repr`]) counts.
pub(crate) fn holds_any(
    (ty, declared): (&T, &T),
    (ann, init): (Option<&str>, ExprId),
    (ast, types): (&Ast, &HashMap<ExprId, T>),
    widened: bool,
) -> bool {
    if *ty == T::Any {
        return match ann {
            None => any_cast(init, ast, types) && matches!(types.get(&init), Some(T::Array(_))),
            Some(_) => cast_face(declared, init, ast, types).is_some(),
        };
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
    let Type::Arr(_) = slot else { return None };
    if any_cast(init, ast, types) || held_read(ann, init, (ast, types), widened) {
        return Some(Type::Any);
    }
    let ssa = SsaSlot(slot, arr_layouts);
    let mut hold = store_hold(&ssa, init, ast, types);
    if widened && ssa.elem().is_some_and(|e| held(&e)) {
        hold = hold.join(Hold::Elems(1));
    }
    binding_layer(hold).map(|n| held_repr(slot, n, arr_layouts))
}
