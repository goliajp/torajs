//! The `try` statement arm of the statement walk.

use super::super::{Analysis, Scope};
use crate::ast::Stmt;
use crate::ast::type_ann::{array, kw};

impl Analysis<'_> {
    pub(super) fn walk_try(&mut self, s: &Stmt, scope: &Scope) {
        let Stmt::Try {
            body,
            catch_param,
            catch_type,
            catch_body,
            finally_body,
            ..
        } = s
        else {
            return;
        };
        // The catch binding reads the same raw slot every throw
        // writes, so the two share one class — the promise
        // `value` shape. Gated on the number domain for the
        // same reason that one is: a slot carries any type, and
        // gluing a non-numeric face into the numeric class
        // poisons it. A written `number` binds at f64 whatever
        // the throws wrote (the binding reads the slot's tag and
        // widens an integer), so it is an f64 write of its own
        // and leaves the throw sites' class alone. A written array
        // type binds the thrown cell itself (`typed_catch_seed`), not a
        // number out of the slot, so it stays out of that class.
        let array_ann = catch_type
            .as_deref()
            .is_some_and(|t| array::suffix_array_elem(t.trim()).is_some());
        if let Some(p) = catch_param
            && super::super::container_methods::in_number_domain(catch_type)
            && !array_ann
            && let Some(k) = self.resolve(p, scope)
        {
            if catch_type.as_deref().map(str::trim) == Some(kw::NUMBER) {
                self.add_constraint(k, super::super::magnitude::f64_flow());
            } else {
                self.uf.union(&self.keys, self.keys.thrown(), k);
            }
        }
        if let (Some(p), Some(ann)) = (catch_param, catch_type) {
            self.typed_catch_seed(p, ann, scope);
        }
        let fin = finally_body.as_deref().unwrap_or(&[]);
        for part in [&body[..], &catch_body[..], fin] {
            self.scoped(|a| part.iter().for_each(|bs| a.walk_stmt(bs, scope)));
        }
    }
}
