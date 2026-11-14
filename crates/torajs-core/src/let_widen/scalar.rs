//! A primitive of one type stored into an inferred slot of another.
//!
//! `function scale(x, k) { return x * k }` answers a Number for
//! `scale(1, 2)` and a BigInt for `scale(1n, 2n)`, and
//! `let r = scale(1, 2); r = scale(1n, 2n)` is legal: TS types both
//! calls `any` (the parameters are implicitly `any`) and §13.15.2
//! stores the BigInt as it is. The compiler names each call's type, so
//! the binding, the array element or the object literal field it
//! inferred from the first holds a value of another type after the
//! second; the binding is `any` from its declaration, as for any other
//! value of another kind stored into an inferred slot. The syntactic
//! families miss it because a call does not classify. Two typed
//! primitives of different types never admit each other, so a program
//! this widens was refused before, and no typed binding loses its lane.

use crate::check::Type;

/// Whether a value typed `value` stored into a slot typed `slot` is a
/// primitive of another type than the slot's.
pub(super) fn scalars_meet(slot: Option<&Type>, value: Option<&Type>) -> bool {
    match (slot.and_then(primitive), value.and_then(primitive)) {
        (Some(a), Some(b)) => a != b,
        _ => false,
    }
}

fn primitive(t: &Type) -> Option<Type> {
    match t {
        Type::Number | Type::BigInt | Type::String | Type::Boolean => Some(t.clone()),
        Type::Literal(l) => Some(l.base()),
        _ => None,
    }
}
