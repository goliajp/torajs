//! The initialization of a generator's lifted local, checked against
//! the slot type the desugar gave the field.

/// The request that types lifted local `field` of iterator class
/// `class` as `ann`, the type the checker gave its initializer.
pub(crate) fn guessed_field_request(class: &str, field: &str, ann: &str) -> String {
    format!("{class}.{field}={ann}")
}
