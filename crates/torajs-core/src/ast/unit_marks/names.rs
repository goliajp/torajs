//! The names a unit gives its inits, under its module's key.

use super::{UnitSource, UnitSpec};

impl UnitSpec {
    /// The function a class's prologue lowers to when the unit splits
    /// it by class: the key's `init.<class>` member.
    pub fn class_init_name(&self, class: &str) -> String {
        self.key.member(&format!("init.{class}"))
    }

    /// Whether `name` is the init of one class's prologue: only a unit
    /// that splits its prologue by class has such inits.
    pub fn is_class_init(&self, name: &str) -> bool {
        self.source.splits_inits_by_class() && is_class_role(self.key.member_of(name))
    }

    /// The name of the function its top level lowers to: the key's
    /// `init` member.
    pub fn init_name(&self) -> String {
        self.key.member("init")
    }
}

impl UnitSource {
    /// Whether a unit compiled from this gives each class's prologue
    /// an init of its own: one compiled from injected classes, which a
    /// program links class by class.
    pub fn splits_inits_by_class(self) -> bool {
        matches!(self, UnitSource::ErrorHierarchy | UnitSource::Streams)
    }
}

/// Whether `role` is `init.` and a class name.
pub(super) fn is_class_role(role: Option<&str>) -> bool {
    role.and_then(|r| r.strip_prefix("init."))
        .is_some_and(|c| !c.is_empty())
}
