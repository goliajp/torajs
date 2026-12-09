//! A method that stores values into its receiver's elements (`push`,
//! `unshift`, `splice`'s items, `fill`'s value) handed `v: any`, on a
//! binding without an annotation whose initializer is an array of an
//! object layout, or `v` a primitive of another type than the elements
//! (`super::scalar`).
//!
//! The element type is the compiler's inference from the initializer,
//! and `v` may hold a value of any kind, which the method stores as it
//! is (§23.1.3). An inferred slot never rejects a value at run time (only an
//! annotation the program wrote does), so the binding is `any` from its declaration:
//! its elements are read through the dynamic lane, each as what it is.
//! An annotated binding keeps its element type; the lowering casts the
//! value into it (`ssa_lower_checked_cast::obj`).
//!
//! `(k as any)++` on a binding whose type is not numeric is the other
//! write scanned here. The update steps `k`'s value to a number and
//! stores it (§13.4.4.1), converting nothing on the way in, so a
//! `string` or object binding ends up holding a number. The checker
//! types such an update `any` (`check_type_of_post_incr`), and the
//! binding is widened the way an assignment of an `any` value widens
//! it: it holds an `any` value from its declaration. An update without
//! an assertion never stores a value of another type, so it is not
//! scanned.

use super::Walker;
use crate::ast::{Expr, ExprId};
use crate::check::Type;
use crate::num_width::container_methods::{stores, written_positions};

impl Walker<'_> {
    pub(super) fn scan_push(&mut self, callee: ExprId, args: &[ExprId]) {
        let Some(types) = self.types else { return };
        let Expr::Member { obj, name } = self.ast.get_expr(callee) else {
            return;
        };
        if !stores(name).is_some_and(|s| s.array_elems && s.in_place) {
            return;
        }
        let Some(init) = self.inferred_init(*obj) else {
            return;
        };
        let Some(Type::Array(el)) = types.get(&init) else {
            return;
        };
        // a generator's iterator meeting its twin's is a value of
        // another kind too (`super::twin`)
        let object_elem = matches!(**el, Type::Struct(_) | Type::ClassRef(_));
        let written = &args[written_positions(self.ast, name, args)];
        if written.iter().any(|a| {
            object_elem
                && (types.get(a) == Some(&Type::Any)
                    || super::twin::twin_meet(types, self.ast, el, *a))
                || super::scalar::scalars_meet(Some(el), types.get(a))
        }) {
            self.out.insert(init);
        }
    }

    pub(super) fn walk_update(&mut self, update: ExprId, target: ExprId) {
        if self.ast.asserted_targets.contains_key(&target) {
            self.scan_assign(target, update);
        }
        self.walk_expr(target);
    }
}
