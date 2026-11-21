//! The checker's half of [`crate::ast::face_slots`]: the admit points
//! of a property slot (a field store, an object literal's field against
//! a declared struct type) and of a return slot record the slot when the
//! stored function value has another face than the slot's type, as the
//! `let` lane does for a binding (`check_stmt_let_decl::fn_face_slot`).
//!
//! A binding with no annotation initialized by a call of a function in
//! the return census (`const h = ret()`) holds that value too, so it
//! joins the binding census. That verdict reads the census while the
//! program is still being checked, as does the typing of a call through
//! a census slot; a store checked after such a read enters the census
//! too late for it, so the program is checked again with the census
//! seeded (`check_entry::fixpoint_with`). Only a key some read asked
//! for before its store marks the run [`Reads::stale`].

use std::collections::{HashMap, HashSet};

use crate::ast::type_ann::marker;
use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

mod arms;
mod elems;
mod fields;
mod made;
mod reach;
pub(crate) use arms::arms;
pub(crate) use elems::{
    elem_hit, elem_read, elem_source, elem_value, fn_arrays, is_fn_elem, record_array_flow,
    record_arrlit_census, record_elem_store,
};
pub(crate) use fields::{
    field_of_read, field_read, is_fn_field, owner_key, record_field_assign, record_objlit_census,
    record_objlit_stores,
};
pub(crate) use made::record_made_array;

/// What the reads of one run asked the census for and did not find: a
/// field by its name alone (whatever the receiver), a function by its
/// name. Every call through a field asks, so the question allocates
/// nothing once its name is on record.
#[derive(Debug, Default)]
pub(crate) struct Reads {
    fields: HashSet<String>,
    rets: HashSet<String>,
    /// element types, by spelling
    elems: HashSet<String>,
    /// bindings, by declaration, a call reached before any store
    /// joined them to the census
    lets: HashSet<ExprId>,
    /// parameters, by function, a call reached while the body was
    /// checked before any call joined them to the census
    params: HashSet<(String, String)>,
    /// a store entered a key some read had already asked for
    pub(crate) stale: bool,
}

fn remember(set: &mut HashSet<String>, name: &str) {
    if !set.contains(name) {
        set.insert(name.to_string());
    }
}

/// Does function `g` return such a value? A miss is remembered.
pub(crate) fn ret_read(checker: &mut Checker, g: &str) -> bool {
    let hit = checker.face_slots.rets.contains(g);
    if !hit {
        remember(&mut checker.face_slot_reads.rets, g);
    }
    hit
}

/// The bodies a call through `callee` can run: a function by its name,
/// an instance method by each body the receiver's class can resolve it
/// to (`k.get()`).
pub(crate) fn ret_bodies(types: &HashMap<ExprId, Type>, ast: &Ast, callee: ExprId) -> Vec<String> {
    match ast.get_expr(callee) {
        Expr::Ident(g) => vec![g.clone()],
        Expr::Member { obj, name } => {
            crate::check_type_of_call::fn_face::class_method_decls(types, ast, *obj, name)
        }
        _ => Vec::new(),
    }
}

/// `e` past any non-null assertion (`getG()!`).
pub(crate) fn peel_nonnull(ast: &Ast, mut e: ExprId) -> ExprId {
    while let Expr::As { expr, ty_ann } = ast.get_expr(e)
        && marker::is_nonnull(ty_ann)
    {
        e = *expr;
    }
    e
}

/// Is `e`, past any non-null assertion, a call of a function in the
/// return census that hands back a function (`getG()`, `k.get()`)? The
/// value may be a function of another face than its type spells. Each
/// body asked for is remembered on a miss.
pub(crate) fn ret_value(checker: &mut Checker, ast: &Ast, e: ExprId) -> bool {
    let e = peel_nonnull(ast, e);
    let Expr::Call { callee, .. } = ast.get_expr(e) else {
        return false;
    };
    if !checker.expr_types.get(&e).is_some_and(is_fn_elem) {
        return false;
    }
    let bodies = ret_bodies(&checker.expr_types, ast, *callee);
    rets_read(checker, &bodies)
}

/// Does any of `bodies` return such a value? Each one is asked, so
/// every miss is remembered.
pub(crate) fn rets_read(checker: &mut Checker, bodies: &[String]) -> bool {
    let mut hit = false;
    for g in bodies {
        hit |= ret_read(checker, g);
    }
    hit
}

/// Did a store join the binding declared by `init` to the census
/// (`n = raw` with `raw: any`)? A miss is remembered.
pub(crate) fn let_read(checker: &mut Checker, init: ExprId) -> bool {
    let hit = checker.face_mismatch_lets.contains(&init);
    if !hit {
        checker.face_slot_reads.lets.insert(init);
    }
    hit
}

/// A store joins the binding declared by `init` to the census; a call
/// typed before it is typed again in the next run.
pub(crate) fn record_let_store(checker: &mut Checker, init: ExprId) {
    if checker.face_mismatch_lets.insert(init) {
        checker.face_slot_reads.stale |= checker.face_slot_reads.lets.contains(&init);
    }
}

/// Did a call hand parameter `p` of `owner` a value of another face
/// (`obj.m(mkS(1))` into `m(f: (y?: number) => number)`)? A
/// specialization asks for its generic's verdict too. A miss is
/// remembered.
pub(crate) fn param_read(checker: &mut Checker, owner: &str, p: &str) -> bool {
    let generic = crate::ast::boxed_params::spec_generic(owner);
    let hit = [Some(owner), generic].into_iter().flatten().any(|f| {
        let key = (f.to_string(), p.to_string());
        checker.face_mismatch_params.contains(&key)
    });
    if !hit {
        checker
            .face_slot_reads
            .params
            .insert((owner.to_string(), p.to_string()));
    }
    hit
}

/// A call or a store joins parameter `p` of `owner` to the census; a
/// call through it typed before then (the body checked ahead of the
/// call, as an object literal's method is) is typed again in the next
/// run.
pub(crate) fn record_param(checker: &mut Checker, owner: &str, p: &str) {
    let key = (owner.to_string(), p.to_string());
    if checker.face_mismatch_params.insert(key.clone()) {
        let reads = &checker.face_slot_reads.params;
        checker.face_slot_reads.stale |= reads.contains(&key)
            || reads
                .iter()
                .any(|(f, q)| q == p && crate::ast::boxed_params::spec_generic(f) == Some(owner));
    }
}

/// Do the two signatures differ in a way the calling convention sees?
/// The comparison `check_type_of_call::fn_face::face_ann` makes, without
/// an annotation to re-spell: a parameter past the slot's arity is only
/// handed undefined, and a return the slot discards or the value never
/// produces is never read. An `any` value may be a function of any
/// face, so it differs unless the slot passes no argument and discards
/// the return; a rest-tail slot differs from none, as its calls take
/// the boxed entry anyway.
pub(crate) fn faces_differ(value_ty: &Type, slot_ty: &Type) -> bool {
    // `F | undefined` into `G | undefined` hands over an `F` as well
    let (value_ty, slot_ty) = (
        elems::strip_nullable(value_ty),
        elems::strip_nullable(slot_ty),
    );
    let Type::Function(fps, fret) = slot_ty else {
        return false;
    };
    // a rest-tail slot's calls ride the boxed entry already
    if matches!(fps.last(), Some(Type::Rest(_))) {
        return false;
    }
    let discards = matches!(**fret, Type::Void | Type::Undefined);
    let (aps, aret) = match value_ty {
        Type::Function(aps, aret) => (aps, aret),
        // an `any` value may be a bound or builtin function, whose own
        // entry only the boxed call reaches, whatever the slot passes
        Type::Any => return true,
        _ => return false,
    };
    if matches!(aps.last(), Some(Type::Rest(_))) {
        return true;
    }
    let params = aps.iter().zip(fps).any(|(a, f)| !a.takes_members_of(f));
    let ret = !(fret.takes_members_of(aret) || discards || matches!(**aret, Type::Never));
    params || ret
}

/// A function value handed to a function slot where either side admits
/// `undefined` or `null` (`const g: G | undefined = f`): the two
/// function types past the nullable wrapper, value first.
pub(crate) fn nullable_fn_pair<'t>(
    value_ty: &'t Type,
    slot_ty: &'t Type,
) -> Option<(&'t Type, &'t Type)> {
    let strip = |t: &'t Type| match t {
        Type::Nullable(inner, _) => (inner.as_ref(), true),
        other => (other, false),
    };
    let ((v, vn), (s, sn)) = (strip(value_ty), strip(slot_ty));
    let fns = matches!((v, s), (Type::Function(..), Type::Function(..)));
    (fns && (vn || sn)).then_some((v, s))
}

/// `return value` (typed `value_ty`) from the function being checked,
/// which declares return `ret_ty`.
pub(crate) fn record_return(
    checker: &mut Checker,
    ast: &Ast,
    ret_ty: &Type,
    value: ExprId,
    value_ty: &Type,
) {
    record_objlit_stores(checker, ast, ret_ty, value);
    let held = held_face(checker, ast, ret_ty, value, value_ty);
    if reach::refuse_unreached(checker, ast, (ret_ty, value_ty), &held) {
        return;
    }
    if faces_differ(&held, ret_ty)
        && let Some(owner) = checker.ret_owner.clone()
    {
        record_ret(checker, owner);
    }
}

/// The face to compare a function slot typed `slot_ty` against when it
/// is handed `value` (typed `value_ty`), the one question every store
/// into a function slot asks: a value read out of a census slot (`hs[0]`
/// of an element census array, a binding or parameter whose calls ride
/// the boxed entry) may be a function of any face, whatever its type
/// spells, so it counts as `any`; an immutable binding that took its
/// value's face hands on that face.
pub(crate) fn held_face(
    checker: &mut Checker,
    ast: &Ast,
    slot_ty: &Type,
    value: ExprId,
    value_ty: &Type,
) -> Type {
    if !is_fn_elem(slot_ty) {
        return value_ty.clone();
    }
    if crate::check_stmt_let_decl::fn_face_slot::census_value(checker, ast, value) {
        return Type::Any;
    }
    crate::check_type_of_call::fn_face::held_face(checker, ast, value)
        .unwrap_or_else(|| value_ty.clone())
}

fn record_ret(checker: &mut Checker, owner: String) {
    if !checker.face_slots.rets.contains(&owner) {
        checker.face_slot_reads.stale |= checker.face_slot_reads.rets.contains(&owner);
        checker.face_slots.rets.insert(owner);
    }
}

/// The binding `name` with no annotation initialized by `init` (typed
/// `init_ty`). A `const` holding a closure of the return census is
/// called as that closure (`const r = (): T => mk2(1); r()()`), so the
/// census holds its name too. A binding initialized by a call of a
/// function in the census holds what that returns: it joins the binding
/// census, and the answer says so.
pub(crate) fn ret_slot_let(
    checker: &mut Checker,
    ast: &Ast,
    (name, mutable): (&str, bool),
    init: ExprId,
    init_ty: &Type,
) -> bool {
    match ast.get_expr(init) {
        Expr::Closure { fn_name, .. } if !mutable && checker.face_slots.rets.contains(fn_name) => {
            record_ret(checker, name.to_string());
            false
        }
        // so does one initialized by an element or a field of the
        // census, a method's answer too (`const r = k.get()`), behind
        // `!`, `as` or any other arm
        _ if is_fn_elem(init_ty)
            && crate::check_stmt_let_decl::fn_face_slot::census_read(checker, ast, init) =>
        {
            checker.face_mismatch_lets.insert(init);
            true
        }
        _ => false,
    }
}
