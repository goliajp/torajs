//! The type a call of the injected `structuredClone<T>` answers.
//!
//! The clone is built over `any` and crosses back into `T` at the
//! declared return of the instantiation. A value with an object below
//! its top cannot: a class instance comes back as a plain object (HTML
//! §2.7.3 drops the prototype), which a cast into the class would copy
//! into a fresh instance of it, and two fields sharing one object,
//! which the clone keeps shared, would each be copied into a cell of
//! their own. Neither can an object type literal: the return of a
//! generic instantiation does not run the checked cast into an object
//! layout (`function g<T>(v: T): T { return anyValue as T }` at
//! `{ a: number }` reads the box's bits as the cell). Every other `T`
//! is instantiated at `any`, so the call answers `any`.

use std::collections::HashMap;

use crate::check::Type;

/// The injected function's name and its value type parameter.
pub(crate) const NAME: &str = "structuredClone";
pub(crate) const VALUE_PARAM: &str = "__ScT";

/// Widens the value type parameter of a `structuredClone` call to `any`
/// unless the clone of a value of that type crosses back faithfully.
pub(super) fn narrow(name: &str, type_params: &[String], subst: &mut HashMap<String, Type>) {
    if name != NAME || type_params.first().map(String::as_str) != Some(VALUE_PARAM) {
        return;
    }
    if let Some(t) = subst.get_mut(VALUE_PARAM)
        && !crosses_back(t)
    {
        *t = Type::Any;
    }
}

/// A primitive, or an array, Map, Date or RegExp holding only
/// primitives.
fn crosses_back(t: &Type) -> bool {
    match t {
        Type::Array(e) => primitive(e),
        Type::Map(k, v) => primitive(k) && primitive(v),
        Type::Date | Type::RegExp => true,
        t => primitive(t),
    }
}

fn primitive(t: &Type) -> bool {
    match t {
        Type::Number
        | Type::String
        | Type::Boolean
        | Type::BigInt
        | Type::Null
        | Type::Undefined
        | Type::Literal(_) => true,
        Type::Nullable(t, _) => primitive(t),
        Type::Union(ms) => ms.iter().all(primitive),
        _ => false,
    }
}
