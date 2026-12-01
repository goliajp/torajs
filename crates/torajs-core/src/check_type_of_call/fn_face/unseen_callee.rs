//! A function value of another face handed to a callee whose
//! declaration is not in sight: `pick()(1, (x) => x + 1)`, `op(1, cb)`
//! over `const op = pick()`, `k.g(1, cb)` over a closure field.
//!
//! No clone can take the value's face and no body is in sight to put
//! the parameter in the boxed-entry census, so the call itself rides
//! the callee's boxed entry. Its adapter hands every call through a
//! fn-typed slot to the callee's all-`any` twin, which calls the
//! argument through the argument's own boxed entry: each side reads
//! the value in its own convention. The call is recorded
//! (`FaceSlots::boxed_calls`) and types `any` unless the slot returns
//! nothing, as an `any` argument into an object slot does
//! (`super::super::any_struct_slot`).
//!
//! A builtin's method is not such a callee: the builtin takes the
//! callback through its own entry, which the lowering picks by the
//! value's type.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

/// What a call through a callee with no declaration in sight reaches.
#[derive(Debug, PartialEq)]
pub(crate) enum Callee {
    /// A builtin's method.
    Builtin,
    /// A function value the program stored: a call's result, a
    /// binding, a field, an element.
    UserValue,
    /// A shape whose function type is not read off a stored value (a
    /// getter, a method of an unresolved type, a mixed union).
    Other,
}

/// Record call `eid` as riding its callee's boxed entry when the
/// function argument `arg_ty` reaches slot `param_ty` under another
/// face and `callee` is a stored function value.
pub(super) fn box_call(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: ExprId,
    arg_ty: &Type,
    param_ty: &Type,
) {
    // the callee's kind is a table read; the face costs an annotation
    // spelled and parsed, so a builtin's callback never pays it
    if unseen_callee(checker, ast, callee) != Callee::UserValue {
        return;
    }
    let ann = crate::check::type_to_ann(param_ty);
    if super::let_face_ann(&ann, arg_ty, param_ty) != super::Face::Same {
        record(checker, ast, eid, callee);
    }
}

/// Record call `eid` as riding the boxed entry of `callee` when that is
/// a stored function value out of sight. Returns whether it was.
pub(crate) fn box_unseen_call(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: ExprId,
) -> bool {
    let unseen = unseen_callee(checker, ast, callee) == Callee::UserValue;
    if unseen {
        record(checker, ast, eid, callee);
    }
    unseen
}

/// Record call `eid` as riding the boxed entry of `callee`: the call,
/// the binding it names, and the callee's face, whose closures take the
/// all-`any` twin.
pub(crate) fn record(checker: &mut Checker, ast: &Ast, eid: ExprId, callee: ExprId) {
    checker.face_slots.boxed_calls.insert(eid);
    // the closures a binding callee holds are reached other than
    // through their typed face, and take the twin
    if let Expr::Ident(n) = ast.get_expr(peel(ast, callee)) {
        checker.boxed_callees.bound.insert(n.clone());
    }
    if let Some(face) = (checker.expr_types.get(&peel(ast, callee))).and_then(fn_params)
        && !checker.boxed_callees.faces.contains(face)
    {
        let face = face.clone();
        checker.boxed_callees.faces.push(face);
    }
}

/// What `callee`, whose declaration is not in sight, reaches.
pub(crate) fn unseen_callee(checker: &Checker, ast: &Ast, callee: ExprId) -> Callee {
    let callee = peel(ast, callee);
    let fn_typed = || match checker.expr_types.get(&callee) {
        Some(t) if is_fn(t) => Callee::UserValue,
        _ => Callee::Other,
    };
    match ast.get_expr(callee) {
        Expr::Member { obj, name } => member(checker, *obj, name),
        Expr::Index { obj, index } => match ast.get_expr(*index) {
            Expr::String(key) => member(checker, *obj, &key.to_string_lossy()),
            _ => fn_typed(),
        },
        _ => fn_typed(),
    }
}

/// `recv.name` as a callee.
fn member(checker: &Checker, recv: ExprId, name: &str) -> Callee {
    if builtin_member(checker, recv) {
        return Callee::Builtin;
    }
    match checker.expr_types.get(&recv) {
        Some(t) => recv_kind(checker, t, name),
        None => Callee::Other,
    }
}

/// Is the receiver `recv` a builtin's value, whose methods take a
/// callback through the builtin's own entry? A union is one only when
/// every arm is.
pub(crate) fn builtin_member(checker: &Checker, recv: ExprId) -> bool {
    checker.expr_types.get(&recv).is_some_and(is_builtin)
}

fn is_builtin(t: &Type) -> bool {
    match t {
        Type::Nullable(inner, _) => is_builtin(inner),
        Type::Union(arms) => !arms.is_empty() && arms.iter().all(is_builtin),
        Type::Promise(_)
        | Type::Array(_)
        | Type::Map(..)
        | Type::Set
        | Type::WeakMap
        | Type::WeakSet
        | Type::WeakRef
        | Type::MapIter(_)
        | Type::ArrIter
        | Type::String
        | Type::Literal(_)
        | Type::RegExp
        | Type::Date
        | Type::Symbol
        | Type::Object(_) => true,
        _ => false,
    }
}

/// The receiver type `t`'s member `name` as a callee: a function field
/// or a dictionary's function value is a stored value; a member that is
/// no field (a getter, a method, one inherited from a builtin) is not.
fn recv_kind(checker: &Checker, t: &Type, name: &str) -> Callee {
    match t {
        Type::Nullable(inner, _) => recv_kind(checker, inner, name),
        Type::Union(arms) => {
            let mut kinds = arms.iter().map(|a| recv_kind(checker, a, name));
            let first = kinds.next().unwrap_or(Callee::Other);
            if kinds.all(|k| k == first) {
                first
            } else {
                Callee::Other
            }
        }
        Type::ClassRef(_) => {
            let resolved = crate::check_resolve_class_ref::resolve_class_ref(
                t,
                &checker.class_structs,
                &checker.aliases,
                &checker.generic_alias_decls,
            );
            match resolved {
                Type::Struct(_) => recv_kind(checker, &resolved, name),
                _ => Callee::Other,
            }
        }
        Type::Struct(fields) => match fields.iter().find(|(k, _)| k.lossy() == name) {
            Some((_, f)) if is_fn(f) => Callee::UserValue,
            _ => Callee::Other,
        },
        Type::Dict(_, v) if is_fn(v) => Callee::UserValue,
        _ => Callee::Other,
    }
}

fn is_fn(t: &Type) -> bool {
    fn_params(t).is_some()
}

/// The parameter types of a function type `t`, or of the function a
/// `| undefined` / `| null` over one holds (`mk()?.(…)` where `mk():
/// Op | undefined`).
fn fn_params(t: &Type) -> Option<&Vec<Type>> {
    match t {
        Type::Function(ps, _) => Some(ps),
        Type::Nullable(inner, _) => match &**inner {
            Type::Function(ps, _) => Some(ps),
            _ => None,
        },
        _ => None,
    }
}

/// `callee` past casts and non-null assertions.
fn peel(ast: &Ast, mut e: ExprId) -> ExprId {
    while let Expr::As { expr, .. } = ast.get_expr(e) {
        e = *expr;
    }
    e
}
