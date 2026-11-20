//! The field list a type alias declaration carries: one entry under the
//! reserved key `__alias__`, holding the aliased annotation.

use crate::ast::PropKey;

/// The reserved field key a type alias declaration stores its target
/// under.
pub(crate) const ALIAS_KEY: &str = "__alias__";

/// The fields of `type Name = ann`.
pub(crate) fn alias_fields(ann: String) -> Vec<(PropKey, String)> {
    vec![(PropKey::from(ALIAS_KEY), ann)]
}
