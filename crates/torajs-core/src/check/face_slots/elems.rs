//! The element slots of the census
//! ([`crate::ast::face_slots::FaceSlots::elems`]): an array of a
//! function type some store handed a function value of another face.
//!
//! `hs[0] = f` with `f: any` into `((x: number) => number)[]` leaves a
//! function compiled in its own face (`(x: any) => any`) where the
//! element type promises the typed one, so a direct call through the
//! element passed an f64 the body read as a box. A call through such an
//! element rides the boxed entry instead, whose adapter unboxes per the
//! stored value's own face, and the checker types it `any`: what the
//! stored function returns is not known (`check_type_of_call::fn_slot_ret`).
//!
//! The key is the element type's spelling, not the binding: an array
//! value moves between bindings of its type (a parameter, a field, a
//! returned value), and each of them reads the elements it holds.

use crate::ast::type_ann::marker;
use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};
use crate::check_stmt_let_decl::fn_face_slot::census_value;

/// Is `elem` a function element type, `undefined` or `null` allowed
/// (`(F | undefined)[]`)? A store compares faces past the nullable
/// wrapper (`faces_differ`), so the census key does too.
pub(crate) fn is_fn_elem(elem: &Type) -> bool {
    matches!(strip_nullable(elem), Type::Function(..))
}

pub(super) fn strip_nullable(t: &Type) -> &Type {
    match t {
        Type::Nullable(inner, _) => inner.as_ref(),
        other => other,
    }
}

/// The census key of a function element type `elem`: the function
/// type's spelling, so `F[]` and `(F | undefined)[]` share it.
pub(super) fn key_of(elem: &Type) -> Option<String> {
    is_fn_elem(elem).then(|| crate::check::type_to_ann(strip_nullable(elem)))
}

/// Does an array typed `arr` hold such a value in its elements? The
/// lowering's question, asked of the census the checker left.
pub(crate) fn elem_hit(census: &crate::ast::face_slots::FaceSlots, arr: &Type) -> bool {
    !census.elems.is_empty()
        && matches!(arr, Type::Array(elem) if key_of(elem).is_some_and(|k| census.elems.contains(&k)))
}

/// The census key of an array typed `arr` when its elements hold such
/// a value; a miss is remembered.
pub(crate) fn elem_read(checker: &mut Checker, arr: &Type) -> Option<String> {
    let Type::Array(elem) = arr else {
        return None;
    };
    let key = key_of(elem)?;
    if checker.face_slots.elems.contains(&key) {
        return Some(key);
    }
    super::remember(&mut checker.face_slot_reads.elems, &key);
    None
}

/// The array expression whose element `e` hands over: an index
/// (`hs[i]`), a method that returns an element (`hs.at(i)`, `pop`,
/// `shift`, `find`, `findLast`) or may return one its accumulator held
/// (`reduce`, `reduceRight`), each also behind a non-null assertion.
pub(crate) fn elem_source(ast: &Ast, e: ExprId) -> Option<ExprId> {
    match ast.get_expr(e) {
        Expr::Index { obj, .. } => Some(*obj),
        Expr::As { expr, ty_ann } if marker::is_nonnull(ty_ann) => elem_source(ast, *expr),
        Expr::Call { callee, .. } => match ast.get_expr(*callee) {
            Expr::Member { obj, name }
                if matches!(
                    name.as_str(),
                    "at" | "pop" | "shift" | "find" | "findLast" | "reduce" | "reduceRight"
                ) =>
            {
                Some(*obj)
            }
            _ => None,
        },
        _ => None,
    }
}

/// The census key of the array a function value `e` was read out of
/// ([`elem_source`]), when its elements hold such a value.
pub(crate) fn elem_value(checker: &mut Checker, ast: &Ast, e: ExprId) -> Option<String> {
    let obj = elem_source(ast, e)?;
    if !checker.expr_types.get(&e).is_some_and(is_fn_elem) {
        return None;
    }
    let arr = checker.expr_types.get(&obj)?.clone();
    elem_read(checker, &arr)
}

/// A store of `value` (typed `value_ty`) into an element of an array
/// of `elem_ty`, compared by the face the value holds
/// ([`super::held_face`]).
pub(crate) fn record_elem_store(
    checker: &mut Checker,
    ast: &Ast,
    elem_ty: &Type,
    (value, value_ty): (ExprId, &Type),
) {
    let value_ty = super::held_face(checker, ast, elem_ty, value, value_ty);
    enter_store(checker, elem_ty, &value_ty);
}

/// A store of a value whose face is `value_ty` into an element of an
/// array of `elem_ty`.
pub(super) fn enter_store(checker: &mut Checker, elem_ty: &Type, value_ty: &Type) {
    if !super::faces_differ(value_ty, elem_ty) {
        return;
    }
    if let Some(key) = key_of(elem_ty) {
        enter(checker, key);
    }
}

/// Are `a` and `b` both arrays of a function element type?
pub(crate) fn fn_arrays(a: &Type, b: &Type) -> bool {
    matches!((a, b), (Type::Array(x), Type::Array(y)) if is_fn_elem(x) && is_fn_elem(y))
}

/// An array value typed `value_ty` handed to a slot typed `slot_ty` of
/// another function element type (`const b: G[] = a` with `a: F[]`):
/// one array, read and written under both element types, so the two
/// keys are aliased and a store through either reaches the calls
/// through the other. When the two faces differ, each one's functions
/// already sit in the other's slots, and both keys enter. Either side
/// may admit `undefined` (`const b: G[] | undefined = a`): the array
/// it holds is the same one.
pub(crate) fn record_array_flow(checker: &mut Checker, slot_ty: &Type, value_ty: &Type) {
    let (Type::Array(s), Type::Array(v)) = (strip_nullable(slot_ty), strip_nullable(value_ty))
    else {
        return;
    };
    let (Some(ks), Some(kv)) = (key_of(s), key_of(v)) else {
        return;
    };
    if ks == kv {
        return;
    }
    let aliases = &mut checker.face_slots.elem_aliases;
    aliases.insert((ks.clone(), kv.clone()));
    aliases.insert((kv.clone(), ks.clone()));
    let differ = super::faces_differ(v, s) || super::faces_differ(s, v);
    for (k, other) in [(ks.clone(), &kv), (kv.clone(), &ks)] {
        if differ || checker.face_slots.elems.contains(other) {
            enter(checker, k);
        }
    }
}

/// `key` and every key aliased to it enter the census; a read that
/// asked for one of them before marks the run stale.
fn enter(checker: &mut Checker, key: String) {
    let mut todo = vec![key];
    while let Some(k) = todo.pop() {
        if checker.face_slots.elems.contains(&k) {
            continue;
        }
        checker.face_slot_reads.stale |= checker.face_slot_reads.elems.contains(&k);
        todo.extend(
            (checker.face_slots.elem_aliases.iter())
                .filter(|(a, _)| *a == k)
                .map(|(_, b)| b.clone()),
        );
        checker.face_slots.elems.insert(k);
    }
}

/// The elements of the array literal `value` admitted into a slot typed
/// `slot_ty` (`F[] | undefined` holds the literal as `F[]` does); a
/// spread element hands over values already in an array.
pub(crate) fn record_arrlit_stores(
    checker: &mut Checker,
    ast: &Ast,
    slot_ty: &Type,
    value: ExprId,
) {
    let (Type::Array(elem), Expr::Array(els)) = (strip_nullable(slot_ty), ast.get_expr(value))
    else {
        if let Some(value_ty) = checker.expr_types.get(&value).cloned() {
            record_array_flow(checker, slot_ty, &value_ty);
        }
        return;
    };
    if key_of(elem).is_none() {
        return;
    }
    for &el in els {
        // a spread hands over the elements of its source
        let (src, spread) = match ast.get_expr(el) {
            Expr::Spread { expr } => (*expr, true),
            _ => (el, false),
        };
        match checker.expr_types.get(&src).cloned() {
            Some(t) if !spread => record_elem_store(checker, ast, elem, (src, &t)),
            Some(Type::Array(t)) => enter_store(checker, elem, &t),
            Some(Type::Any) => enter_store(checker, elem, &Type::Any),
            _ => {}
        }
    }
}

/// The elements `els` of an array literal of function element type
/// `elem`, whatever slot takes it (`const xs = [getG()]`): an element
/// read out of a census slot may be a function of another face.
pub(crate) fn record_arrlit_census(checker: &mut Checker, ast: &Ast, elem: &Type, els: &[ExprId]) {
    let Some(key) = key_of(elem) else {
        return;
    };
    if els.iter().any(|&e| census_value(checker, ast, e)) {
        enter(checker, key);
    }
}
