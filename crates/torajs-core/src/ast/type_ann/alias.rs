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

/// The aliased annotation, when `fields` is a type alias's field list:
/// exactly one entry, under `ALIAS_KEY`.
pub(crate) fn alias_target(fields: &[(PropKey, String)]) -> Option<&str> {
    match fields {
        [(k, t)] if *k == ALIAS_KEY => Some(t.as_str()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_reads_a_lone_alias_entry_only() {
        assert_eq!(
            alias_target(&alias_fields("number[]".into())),
            Some("number[]")
        );
        let two = vec![
            (PropKey::from(ALIAS_KEY), "a".to_string()),
            (PropKey::from("x"), "b".to_string()),
        ];
        assert_eq!(alias_target(&two), None);
        assert_eq!(alias_target(&[(PropKey::from("x"), "b".to_string())]), None);
        assert_eq!(alias_target(&[]), None);
    }
}
