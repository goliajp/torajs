//! An object literal whose properties are spelled in another order
//! than the struct type it is checked against: `const a: A = { x: 1,
//! b: "q" }` with `type A = { b: string; x: number }` is legal, since
//! assignability is by property name and §10.1.11.1 enumerates `a` in
//! creation order. The struct arms of the assignability lattice
//! compare fields by position (class prefix subtyping depends on
//! that), so the literal's type is first put in the declared order.
//!
//! Only a literal written directly in a position whose lowering stores
//! it in the declared layout is reordered: a let / const initializer,
//! an assignment, a field store, a `return`, a call argument, a
//! `yield`, a `push` argument, and, under one of those, a nested
//! literal in a struct-typed field or an element of an array literal
//! whose element type is the struct. A nullable slot (`A | null`,
//! `A | undefined`, an optional field) stores the struct itself, so
//! its inner type is the one the literal is put in. The lowering reads
//! the storage order back off the literal's recorded type, which is
//! why every reordered literal records it.
//!
//! A value that first flows through an unannotated binding keeps its
//! own order and is still refused, an `as` cast included: its cell is
//! laid out in that order, and a read at the declared offsets would
//! answer the wrong slot.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

mod absent;
mod ternary;

pub(crate) use absent::literal_absent_fields;
use absent::plain_entries;

/// `value_ty` in the field order of `to` when `value` is an object
/// literal (or an array literal of them, at any depth) spelling the
/// same plain property names in another order; otherwise `value_ty`
/// unchanged.
pub(crate) fn in_declared_order(
    checker: &mut Checker,
    ast: &Ast,
    to: &Type,
    value: ExprId,
    value_ty: Type,
) -> Type {
    in_order(checker, ast, to, value, value_ty, NullishArm::Refuse)
}

/// What a conditional's `undefined` / `null` arm that `to` does not
/// spell meets: a store into a slot of that type refuses it (TS2322);
/// an `as` assertion (comparable, not assignable) and a type variable
/// an earlier argument bound (the binding can still widen to take the
/// arm) keep the branch join.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum NullishArm {
    Refuse,
    Keep,
}

/// [`in_declared_order`] where an unspelled nullish arm meets `arm`.
pub(crate) fn in_order(
    checker: &mut Checker,
    ast: &Ast,
    to: &Type,
    value: ExprId,
    value_ty: Type,
    arm: NullishArm,
) -> Type {
    let value_ty = ternary::declared_join(checker, ast, to, value, value_ty, arm);
    crate::check_stmt_let_decl::contextual_array::refuse_unfit_elems(
        checker, ast, value, to, &value_ty,
    );
    let mut records = Vec::new();
    let Some(ty) = reorder(checker, ast, to, value, &value_ty, &mut records) else {
        return value_ty;
    };
    // the literal's recorded type is its storage order: the lowering
    // stores the cell in that layout whether or not its position names
    // the declared layout
    checker.expr_types.extend(records);
    ty
}

/// A cast of `value` to `to`, with an object literal first put in the
/// declared order: a cell of another value created in another field
/// order is refused, since a cast moves no slots and the typed reads
/// behind it would answer the wrong ones.
pub(crate) fn cast_in_declared_order(
    checker: &mut Checker,
    ast: &Ast,
    to: &Type,
    value: ExprId,
    value_ty: Type,
) -> Result<(), String> {
    let ty = in_order(checker, ast, to, value, value_ty, NullishArm::Keep);
    if same_names_other_order(checker, to, &ty, &mut Vec::new()) {
        return Err(format!(
            "cannot cast {ty:?} to {to:?}: the same fields in another order"
        ));
    }
    Ok(())
}

/// Does `from` hold a struct with the field names of the struct `to`
/// expects at the same position (in a nullable slot, an array element
/// or a field, at any depth) but in another order?
fn same_names_other_order(
    checker: &Checker,
    to: &Type,
    from: &Type,
    seen: &mut Vec<(Type, Type)>,
) -> bool {
    // class types can be recursive: each class pair is walked once
    if matches!(to, Type::ClassRef(_)) || matches!(from, Type::ClassRef(_)) {
        let pair = (to.clone(), from.clone());
        if seen.contains(&pair) {
            return false;
        }
        seen.push(pair);
    }
    let resolve = |t: &Type| {
        crate::check::resolve_class_ref(
            t,
            &checker.class_structs,
            &checker.aliases,
            &checker.generic_alias_decls,
        )
    };
    match (&resolve(to), &resolve(from)) {
        (Type::Nullable(t, _), Type::Nullable(f, _)) | (Type::Array(t), Type::Array(f)) => {
            same_names_other_order(checker, t, f, seen)
        }
        (Type::Nullable(t, _), f) => same_names_other_order(checker, t, f, seen),
        (Type::Struct(tf), Type::Struct(ff)) => {
            if tf.len() != ff.len() || !tf.iter().all(|(n, _)| ff.iter().any(|(m, _)| m == n)) {
                return false;
            }
            tf.iter().zip(ff).any(|((tn, tt), (fname, ft))| {
                tn != fname || same_names_other_order(checker, tt, ft, seen)
            })
        }
        _ => false,
    }
}

fn reorder(
    checker: &Checker,
    ast: &Ast,
    to: &Type,
    value: ExprId,
    value_ty: &Type,
    records: &mut Vec<(ExprId, Type)>,
) -> Option<Type> {
    if let Type::Nullable(inner, _) = to {
        return reorder(checker, ast, inner, value, value_ty, records);
    }
    // a class instance is built by its constructor, never by a literal
    // that leaves a field out
    let class_slot = matches!(to, Type::ClassRef(c) if checker.class_names.contains(c));
    let to = crate::check::resolve_class_ref(
        to,
        &checker.class_structs,
        &checker.aliases,
        &checker.generic_alias_decls,
    );
    // the null arm of a nullable slot has no layout; a cell in it is
    // stored as the inner struct
    if let Type::Nullable(inner, _) = &to {
        return reorder(checker, ast, inner, value, value_ty, records);
    }
    match ast.get_expr(value) {
        Expr::ObjectLit { fields } => reorder_object(
            checker,
            ast,
            (&to, !class_slot),
            value,
            fields,
            value_ty,
            records,
        ),
        Expr::Array(elems) => reorder_array(checker, ast, &to, value, elems, records),
        _ => None,
    }
}

/// A literal that leaves out an optional member (`a?: T`; a required
/// `a: T | undefined` may not be left out, TS2741) is recorded with the
/// declared field list too: the field is no own property of the cell
/// (§10.1.11), and the lowering stores the slot's undefined and marks
/// the field absent. `to.1` says whether the slot may take such a
/// literal at all.
fn reorder_object(
    checker: &Checker,
    ast: &Ast,
    to: (&Type, bool),
    value: ExprId,
    entries: &[(crate::ast::PropKey, ExprId)],
    value_ty: &Type,
    records: &mut Vec<(ExprId, Type)>,
) -> Option<Type> {
    let (to, admits_absent) = to;
    let (Type::Struct(to_fields), Type::Struct(from_fields)) = (to, value_ty) else {
        return None;
    };
    let absent = to_fields.len().checked_sub(from_fields.len())?;
    if !plain_entries(entries) || (absent > 0 && !admits_absent) {
        return None;
    }
    let mut out = Vec::with_capacity(to_fields.len());
    let mut changed = false;
    let mut missing = 0;
    for (k, (name, to_ty)) in to_fields.iter().enumerate() {
        let Some(pos) = from_fields.iter().position(|(n, _)| n == name) else {
            if !to_fields.is_optional(name) {
                return None;
            }
            missing += 1;
            changed = true;
            out.push((name.clone(), to_ty.clone()));
            continue;
        };
        changed |= pos != k;
        let from_ty = &from_fields[pos].1;
        // the last spelling of a repeated key is the one that lands
        let inner = entries.iter().rev().find(|(n, _)| n == name).map(|e| e.1);
        let ty = match inner.and_then(|e| reorder(checker, ast, to_ty, e, from_ty, records)) {
            Some(t) => {
                changed = true;
                t
            }
            None => from_ty.clone(),
        };
        out.push((name.clone(), ty));
    }
    // every field the literal spells has to be one the type declares
    if !changed || missing != absent {
        return None;
    }
    let ty = Type::Struct(out.into());
    records.push((value, ty.clone()));
    Some(ty)
}

/// An array literal under an array type: every element literal is put
/// in the element type's order, and the array takes the element type
/// the literal's own typing would give its elements in that order
/// (`check_type_of_array`): the reordered struct when every element
/// fits it, `Any` once one does not (a `null`, an `any` value). Either
/// way each reordered element keeps its record, so it is stored in the
/// declared layout the typed reads of it use.
fn reorder_array(
    checker: &Checker,
    ast: &Ast,
    to: &Type,
    value: ExprId,
    elems: &[ExprId],
    records: &mut Vec<(ExprId, Type)>,
) -> Option<Type> {
    let Type::Array(to_elem) = to else {
        return None;
    };
    let mark = records.len();
    let mut changed = false;
    let mut tys: Vec<Option<Type>> = Vec::with_capacity(elems.len());
    for &e in elems {
        let ty = match ast.get_expr(e) {
            // a spread contributes its source's element type, as the
            // literal's own typing reads it
            Expr::Spread { expr } => match checker.expr_types.get(expr) {
                Some(src) => Some(spread_elem(src)),
                None => return undo(records, mark),
            },
            // an empty inner literal takes its type from its siblings
            Expr::Array(els) if els.is_empty() => None,
            _ => {
                let Some(ety) = checker.expr_types.get(&e).cloned() else {
                    return undo(records, mark);
                };
                match reorder(checker, ast, to_elem, e, &ety, records) {
                    Some(t) => {
                        changed = true;
                        Some(t)
                    }
                    None => Some(ety),
                }
            }
        };
        tys.push(ty);
    }
    if !changed {
        return None;
    }
    let ty = Type::Array(Box::new(crate::check_type_of_array::unified_elem_ty(
        checker, &tys,
    )));
    records.push((value, ty.clone()));
    Some(ty)
}

fn spread_elem(src: &Type) -> Type {
    match src {
        Type::Nullable(inner, _) => spread_elem(inner),
        Type::Array(t) => (**t).clone(),
        Type::String => Type::String,
        _ => Type::Any,
    }
}

fn undo(records: &mut Vec<(ExprId, Type)>, mark: usize) -> Option<Type> {
    records.truncate(mark);
    None
}
