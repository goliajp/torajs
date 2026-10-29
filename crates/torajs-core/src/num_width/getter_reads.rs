//! A read of a class accessor runs its getter (the property's [[Get]]
//! calls the getter, ES §10.1.8.1 OrdinaryGet step 7), so the number it
//! yields is the getter's result, not anything stored under the
//! property's name. Nothing writes `Field(class, prop)` for a
//! getter-only property, so without an edge that field kept its default
//! I64 and `b.val + 1` over a getter returning `1.5` answered `2`.

use super::magnitude::Mag;
use super::{Analysis, W};

impl Analysis<'_> {
    /// Width edges from the result of the class getter `fname` into the
    /// property it answers on its declaring class.
    pub(super) fn getter_result_edges(&mut self, fname: &str) {
        let ast = self.ast;
        let mut props: Vec<_> = (ast.accessor_getters.iter())
            .filter(|(_, f)| *f == fname)
            .map(|((class, prop), _)| (class, prop))
            .collect();
        props.sort();
        let rk = self.keys.ret(fname);
        for (class, prop) in props {
            let ck = self.keys.class(class);
            let fk = self.keys.field(ck, prop);
            self.mark_containerish(ck);
            self.mark_containerish(fk);
            self.add_container_constraint(fk, (W::Num(vec![(rk, false)]), Mag::Slot(rk)));
        }
    }
}
