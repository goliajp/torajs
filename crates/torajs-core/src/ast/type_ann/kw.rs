//! The keyword annotations: `any`, `void`, the scalar kinds and the
//! other spellings that are a single word.

pub(crate) const ANY: &str = "any";
pub(crate) const ANY_ARRAY: &str = "any[]";
pub(crate) const VOID: &str = "void";
pub(crate) const NUMBER: &str = "number";
pub(crate) const STRING: &str = "string";
pub(crate) const BOOLEAN: &str = "boolean";
pub(crate) const NULL: &str = "null";
pub(crate) const THIS: &str = "this";

pub(crate) fn any() -> String {
    ANY.to_string()
}

pub(crate) fn any_array() -> String {
    ANY_ARRAY.to_string()
}

pub(crate) fn void() -> String {
    VOID.to_string()
}

pub(crate) fn number() -> String {
    NUMBER.to_string()
}

pub(crate) fn boolean() -> String {
    BOOLEAN.to_string()
}

pub(crate) fn null() -> String {
    NULL.to_string()
}

/// The polymorphic `this` type, as written in a type position.
pub(crate) fn this() -> String {
    THIS.to_string()
}
