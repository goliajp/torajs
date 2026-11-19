//! The field list a type alias declaration carries: one entry under the
//! reserved key `__alias__`, holding the aliased annotation.

use crate::ast::PropKey;

/// The fields of `type Name = ann`.
pub(crate) fn alias_fields(ann: String) -> Vec<(PropKey, String)> {
    vec![(PropKey::from("__alias__"), ann)]
}
