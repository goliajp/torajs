//! The modifiers a class declaration writes on its fields.

use std::collections::HashSet;

use super::super::PropKey;

#[derive(PartialEq, Debug, Clone, Default)]
pub struct FieldModifiers {
    /// M-OO.5 — `(class_name, field_name)` of the `readonly` fields.
    /// Both instance and static fields can be readonly. check.rs rejects
    /// `obj.field = ...` (instance) and `Class.field = ...` (static)
    /// when the entry is present. Readonly inside the constructor /
    /// class init context is allowed; check.rs's caller-context tracking
    /// lifts the restriction for the same path that visibility uses.
    pub readonly: HashSet<(String, PropKey)>,
    /// `(decl_id, field_name)` of the TS `declare` instance fields: each
    /// states the type of an inherited property and defines nothing.
    /// Keyed by the declaration, which no class rename touches.
    pub declared: HashSet<(u32, PropKey)>,
    /// `(class_name, field_name)` of the fields the source gives no
    /// type: the parser reads one off a literal initializer or takes
    /// `any`.
    pub unannotated: HashSet<(String, PropKey)>,
    /// `(class_name, field_name)` of a generator's lifted locals whose
    /// declaration wrote a type: the state-machine class fields that are
    /// no guess off the initializer, which the checker never asks to
    /// retype.
    pub lifted_annotated: HashSet<(String, PropKey)>,
}

impl FieldModifiers {
    /// Record `field` of `class` as `readonly`.
    pub fn mark_readonly(&mut self, class: &str, field: PropKey) {
        self.readonly.insert((class.to_string(), field));
    }

    /// Record `field` of `class` as written with no type.
    pub fn mark_unannotated(&mut self, class: &str, field: PropKey) {
        self.unannotated.insert((class.to_string(), field));
    }

    /// Record lifted local `field` of state-machine class `class` as
    /// written with a type.
    pub fn mark_lifted_annotated(&mut self, class: &str, field: PropKey) {
        self.lifted_annotated.insert((class.to_string(), field));
    }

    /// Whether `field` of the class declaration `decl_id` is a `declare`
    /// field. The key is built only when the set has a member.
    pub fn is_declared(&self, decl_id: u32, field: &PropKey) -> bool {
        !self.declared.is_empty() && self.declared.contains(&(decl_id, field.clone()))
    }
}
