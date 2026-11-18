//! Field accumulator for one namespace alias.

use std::collections::HashSet;

/// Field accumulator for one namespace alias (`import * as ns from …`).
///
/// Fields accumulate per ALIAS, not per module: a lib's
/// `export * from "m"` re-exports m's names into the SAME namespace
/// object, and m is a separate BFS work item popped later. Claiming is
/// first-writer-wins, and BFS order puts the module closest to the
/// importer first — which is §16.2.3's rule that a module's own export
/// shadows one reached through a star.
pub(in crate::modules) struct NsAccum {
    alias: String,
    /// (importer-visible field spelling, injected local binding) —
    /// the two differ when the deconflict pass mangled a colliding
    /// decl (423-01): the FIELD keeps the export name, the value
    /// Ident references the mangled top-level binding.
    order: Vec<(String, String)>,
    seen: HashSet<String>,
}

impl NsAccum {
    pub(in crate::modules) fn new(alias: String) -> Self {
        Self {
            alias,
            order: Vec::new(),
            seen: HashSet::new(),
        }
    }

    /// The importer-visible binding this object will be assigned to.
    pub(in crate::modules) fn alias(&self) -> &str {
        &self.alias
    }

    pub(in crate::modules) fn fields(&self) -> &[(String, String)] {
        &self.order
    }

    /// Claim the FIELD spelling `name` for this namespace, backed by
    /// the top-level binding `local`. `false` = another module
    /// already contributed the field, so this occurrence is shadowed
    /// and its declaration must NOT inject — a second top-level decl
    /// of the same name is a redeclaration, not an override.
    pub(in crate::modules) fn claim(&mut self, name: &str, local: &str) -> bool {
        if self.seen.insert(name.to_string()) {
            self.order.push((name.to_string(), local.to_string()));
            true
        } else {
            false
        }
    }
}
