//! The keys the walk gives the expressions the shadow census writes a
//! heap member through, and the receivers of the heap member reads the
//! checker typed `any` for such a store (`ShadowFacts::store_sites`,
//! `ShadowFacts::heap_reads`). Their alias classes tell a holder a
//! store reaches apart from one that only shares the member's name.
//!
//! A program with no such read keys nothing here.

use super::{Analysis, Scope, SlotKeyId};
use crate::ast::{Ast, ExprId};
use crate::ssa::id_hash::HashSet;

/// The expressions whose keys the walk records: empty unless some heap
/// member read was typed `any` for a store.
pub(super) fn care(ast: &Ast) -> HashSet<ExprId> {
    let facts = &ast.accessor_field_names.shadowed;
    if facts.heap_reads.is_empty() {
        return HashSet::default();
    }
    let reads = facts.heap_reads.iter().map(|(_, obj, _)| *obj);
    let stores = facts.store_sites.iter().filter_map(|s| s.recv);
    reads.chain(stores).collect()
}

impl Analysis<'_> {
    /// Record the key the walk gave `eid`, when it is cared about.
    #[inline]
    pub(super) fn note_alias_key(&mut self, eid: ExprId, k: SlotKeyId) {
        if !self.alias_care.is_empty() && self.alias_care.contains(&eid) {
            self.alias_keys.insert(eid, k);
        }
    }

    /// A cared expression the walk reaches without keying it (a read of
    /// a member no width asks about) is keyed the way `width_of` keys a
    /// read.
    pub(super) fn walk_alias_key(&mut self, eid: ExprId, scope: &Scope) {
        if self.alias_keys.contains_key(&eid) || !self.alias_care.contains(&eid) {
            return;
        }
        if let Some(k) = self.container_key_lookup(eid, scope) {
            self.alias_keys.insert(eid, k);
        }
    }
}
