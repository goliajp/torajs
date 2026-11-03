//! The modifiers a class declaration writes on its fields.

use std::collections::HashSet;

use super::super::PropKey;

#[derive(Debug, Clone, Default)]
pub struct FieldModifiers {
    /// M-OO.5 — `(class_name, field_name)` of the `readonly` fields.
    /// Both instance and static fields can be readonly. check.rs rejects
    /// `obj.field = ...` (instance) and `Class.field = ...` (static)
    /// when the entry is present. Readonly inside the constructor /
    /// class init context is allowed; check.rs's caller-context tracking
    /// lifts the restriction for the same path that visibility uses.
    pub readonly: HashSet<(String, PropKey)>,
}

impl FieldModifiers {
    /// Record `field` of `class` as `readonly`.
    pub fn mark_readonly(&mut self, class: &str, field: PropKey) {
        self.readonly.insert((class.to_string(), field));
    }
}
