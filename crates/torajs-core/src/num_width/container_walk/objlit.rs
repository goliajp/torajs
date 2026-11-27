//! The object-literal arm of the container-key walk
//! (`container_walk.rs`).

use super::super::{Analysis, Scope, SlotKeyId};
use crate::ast::{ExprId, PropKey};

impl Analysis<'_> {
    /// The anonymous container an object literal `eid` with `fields`
    /// originates, each field's value wired onto its field point.
    pub(super) fn objlit_key(
        &mut self,
        eid: ExprId,
        fields: Vec<(PropKey, ExprId)>,
        scope: &Scope,
    ) -> SlotKeyId {
        let anon = self.keys.anon(eid.0);
        self.mark_containerish(anon);
        for (fname, fe) in fields {
            let fk = self.keys.field(anon, &fname);
            let w = self.flow(fe, scope);
            self.add_container_constraint(fk, w);
            // F5 — a function value stored in a struct-literal
            // field wires the field's `__ret` / `__p{i}`
            // projections onto the function's Ret / Param keys,
            // so the struct-field-fn dispatch face answers
            // width queries from the resident's own class.
            self.fn_value_flow(fk, fe, scope);
            self.store_seed(fe, (fk, false), |_| Vec::new());
            self.objlit_promise_getter(anon, &fname, fk, fe);
            if let Some(ik) = self.container_key_of(fe, scope) {
                // F2-fix — same candidate-side gate as the
                // ArrayLit elems in `container_walk.rs`.
                self.nested_unions.push((fk, ik));
                if fname == "__spread__" {
                    self.spread_field_unions(anon, fe, ik);
                }
            }
        }
        anon
    }
}
