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
pub(crate) const UNKNOWN: &str = "unknown";
pub(crate) const BIGINT: &str = "bigint";
pub(crate) const SYMBOL: &str = "symbol";
pub(crate) const NEVER: &str = "never";
pub(crate) const UNDEFINED: &str = "undefined";

/// Exactly `any`: no trimming.
pub(crate) fn is_any(a: &str) -> bool {
    a == ANY
}

/// Exactly `any` or `unknown`: no trimming.
pub(crate) fn is_any_or_unknown(a: &str) -> bool {
    matches!(a, ANY | UNKNOWN)
}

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

pub(crate) fn string() -> String {
    STRING.to_string()
}

pub(crate) fn boolean() -> String {
    BOOLEAN.to_string()
}

pub(crate) fn never() -> String {
    NEVER.to_string()
}

pub(crate) fn undefined() -> String {
    UNDEFINED.to_string()
}

pub(crate) fn null() -> String {
    NULL.to_string()
}

/// The polymorphic `this` type, as written in a type position.
pub(crate) fn this() -> String {
    THIS.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_tests_take_the_spelling_as_is() {
        assert!(is_any("any"));
        assert!(!is_any(" any"));
        assert!(!is_any("any[]"));
        assert!(!is_any("unknown"));
        assert!(is_any_or_unknown("any"));
        assert!(is_any_or_unknown("unknown"));
        assert!(!is_any_or_unknown("unknown "));
        assert!(!is_any_or_unknown("never"));
    }
}
