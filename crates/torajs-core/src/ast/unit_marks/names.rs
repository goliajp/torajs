//! The names a unit gives its inits, under its module's key.

use super::{UnitSource, UnitSpec};

impl UnitSpec {
    /// The function a class's prologue lowers to when the unit splits
    /// it by class: the key's `init.<class>` member.
    pub fn class_init_name(&self, class: &str) -> String {
        self.key.member(&format!("init.{class}"))
    }

    /// Whether `name` is the init of one class's prologue: only a unit
    /// whose source is the injected hierarchy has such inits.
    pub fn is_class_init(&self, name: &str) -> bool {
        self.source == UnitSource::ErrorHierarchy && is_class_role(self.key.member_of(name))
    }

    /// The name of the function its top level lowers to: the key's
    /// `init` member.
    pub fn init_name(&self) -> String {
        self.key.member("init")
    }
}

/// Whether `role` is `init.` and a class name.
pub(super) fn is_class_role(role: Option<&str>) -> bool {
    role.and_then(|r| r.strip_prefix("init."))
        .is_some_and(|c| !c.is_empty())
}
