//! The type of `await e` (§27.7.5.3 Await; TS `Awaited<T>`).
//!
//! A promise answers its inner type: it is never fulfilled with a
//! thenable (it adopts one instead), unless that type declares a
//! `then`, whose settlement no type tells. A primitive answers
//! itself (§27.2.1.3.2 step 8: a resolution that is not an Object
//! fulfills). An object whose type and class hierarchy have no `then`
//! answers itself when the program is proven to give no object a
//! `then` its type does not show (`ShadowSet::then_closed`): it is
//! then a thenable only as a promise cell under a type that lies (an
//! `as` cast of an `any`), which the lowering tells by the cell's tag.
//! Any other object answers `any`: whether it is a thenable is decided
//! by a `then` it may carry at run time (an expando property, a
//! subclass method), and what that `then` settles with has no type.

use std::collections::HashMap;

use super::{Checker, Type};
use crate::ast::{Ast, Expr, ExprId};

impl Checker {
    pub(super) fn awaited(&self, ast: &Ast, operand: Type) -> Type {
        let has_fn = |f: &str| self.globals.contains_key(f);
        match operand {
            t if promise_or_nullish(&t) => {
                // a union's value is read on the any lane, so its settled
                // type must fold there too
                let union = matches!(t, Type::Union(_));
                let s = settled_type(t);
                if may_be_thenable(&s, ast, &has_fn) || (union && s.clone().lane() != Type::Any) {
                    Type::Any
                } else {
                    s
                }
            }
            Type::Promise(inner) if may_be_thenable(&inner, ast, &has_fn) => Type::Any,
            Type::Promise(inner) => *inner,
            t if settles_as_itself(&t) => t,
            t if settles_as_object(&t)
                && !may_be_thenable(&t, ast, &has_fn)
                && self.proto_shadow.then_closed(ast) =>
            {
                t
            }
            _ => Type::Any,
        }
    }
}

/// The type a value of type `t` settles with (§27.2.1.3.2: a promise
/// adopts the promise it is resolved with, so one level is all a
/// settled value shows). Nullish members settle as themselves.
pub(crate) fn settled_type(t: Type) -> Type {
    match t {
        Type::Promise(v) => settled_type(*v),
        Type::Nullable(v, n) => {
            Type::union_of(std::iter::once(settled_type(*v)).chain(n.types().iter().cloned()))
        }
        Type::Union(ms) => Type::union_of(ms.into_iter().map(settled_type)),
        t => t,
    }
}

/// Is `t` a nullable promise or a union of promises (nullish members
/// aside): every member that is not `null` / `undefined` a promise,
/// and at least one. A promise of `void` answers no: its void lane
/// does not read an `undefined` the nullish spelling hands it.
pub(crate) fn promise_or_nullish(t: &Type) -> bool {
    if !matches!(t, Type::Nullable(..) | Type::Union(_)) {
        return false;
    }
    let mut ms = Vec::new();
    non_nullish_members(t, &mut ms);
    !ms.is_empty()
        && ms
            .iter()
            .all(|m| matches!(m, Type::Promise(inner) if !void_inner(inner)))
}

/// The inner type of the one promise member of a
/// [`promise_or_nullish`] type, when it has exactly one.
pub(crate) fn sole_promise_inner(t: &Type) -> Option<&Type> {
    if !promise_or_nullish(t) {
        return None;
    }
    let mut ms = Vec::new();
    non_nullish_members(t, &mut ms);
    match ms.as_slice() {
        [Type::Promise(inner)] => Some(inner),
        _ => None,
    }
}

/// Does a nullable `t` travel on the any lane (a number, a boolean, a
/// union)?
pub(crate) fn nullable_rides_any(t: &Type) -> bool {
    match t {
        Type::Nullable(v, _) => nullable_rides_any(v),
        Type::Literal(l) => !matches!(l, super::Lit::Str(_)),
        Type::Number | Type::Boolean | Type::Union(_) | Type::Any => true,
        _ => false,
    }
}

fn non_nullish_members<'t>(t: &'t Type, out: &mut Vec<&'t Type>) {
    match t {
        Type::Nullable(v, _) => non_nullish_members(v, out),
        Type::Union(ms) => ms.iter().for_each(|m| non_nullish_members(m, out)),
        Type::Null | Type::Undefined => {}
        t => out.push(t),
    }
}

fn void_inner(t: &Type) -> bool {
    let mut ms = Vec::new();
    non_nullish_members(t, &mut ms);
    ms.iter().any(|m| matches!(m, Type::Void))
}

/// The object types an await may answer as themselves: each lowers to
/// a value whose header tells a promise cell apart, or to a function.
pub(crate) fn settles_as_object(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Struct(_)
            | Type::ClassRef(_)
            | Type::Array(_)
            | Type::Map(..)
            | Type::Set
            | Type::WeakMap
            | Type::WeakSet
            | Type::WeakRef
            | Type::MapIter(_)
            | Type::ArrIter
            | Type::RegExp
            | Type::Date
            | Type::Function(..)
    )
}

/// Did a run that answered `types` type some await of an object as
/// itself (`Checker::awaited`, by a closed `then` proof)?
pub(crate) fn typed_object_await(ast: &Ast, types: &HashMap<ExprId, Type>) -> bool {
    ast.await_value_reads.iter().any(|eid| {
        let Expr::Member { obj, .. } = ast.get_expr(*eid) else {
            return false;
        };
        types.get(obj).is_some_and(settles_as_object)
            && types.get(eid).is_some_and(settles_as_object)
    })
}

/// The types no object value comes in.
fn settles_as_itself(ty: &Type) -> bool {
    match ty {
        Type::Number
        | Type::String
        | Type::Boolean
        | Type::Void
        | Type::Never
        | Type::BigInt
        | Type::Symbol
        | Type::Null
        | Type::Undefined
        | Type::Literal(_)
        | Type::Any
        | Type::TypeVar(_) => true,
        Type::Nullable(t, _) => settles_as_itself(t),
        Type::Union(ts) => ts.iter().all(settles_as_itself),
        _ => false,
    }
}

/// Whether a value of `ty` may carry a `then` member by its type: an
/// object type that has one, or an instance of a class that declares
/// one, inherits one, or has a subclass that declares one (such an
/// instance can sit under the class's type). `has_fn` answers whether
/// a function of that name exists (a class method is `__cm_<C>__then`).
pub(crate) fn may_be_thenable(ty: &Type, ast: &Ast, has_fn: &dyn Fn(&str) -> bool) -> bool {
    match ty {
        Type::Struct(fields) => fields.iter().any(|(k, _)| k.lossy() == "then"),
        Type::ClassRef(c) => {
            let kin = |k: &str| extends(ast, k, c) || extends(ast, c, k);
            std::iter::once(c.as_str())
                .chain(ast.class_parents.keys().map(String::as_str))
                .any(|k| kin(k) && has_fn(&format!("__cm_{k}__then")))
        }
        Type::Nullable(t, _) => may_be_thenable(t, ast, has_fn),
        Type::Union(ts) => ts.iter().any(|t| may_be_thenable(t, ast, has_fn)),
        _ => false,
    }
}

/// Is `class` `base` or one of its subclasses?
fn extends(ast: &Ast, class: &str, base: &str) -> bool {
    let mut cur = Some(class);
    while let Some(c) = cur {
        if c == base {
            return true;
        }
        cur = ast.class_parents.get(c).and_then(|p| p.as_deref());
    }
    false
}
