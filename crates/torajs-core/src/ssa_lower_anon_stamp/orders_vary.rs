//! Whether a cell of a layout may enumerate its own keys otherwise
//! than the layout spells them. Moved out of [`super`].

use crate::ssa;
use crate::ssa::Type;

impl crate::ssa_lower::LowerCtx<'_> {
    /// Whether a cell of static type `ty` can have been created in an
    /// order its layout does not spell (see
    /// [`super::AnonStampPool::foreign_orders`]): an own-property walk over it
    /// must then read the cell's tag at run time instead of unfolding
    /// the layout at compile time.
    pub(crate) fn obj_order_varies(&self, ty: &Type) -> bool {
        let Type::Obj(sid) = ty else {
            return false;
        };
        !self.foreign_orders_of(*sid).is_empty()
    }

    /// [`super::AnonStampPool::foreign_orders`] of the layout `sid`, noting
    /// the program's literal orders on first use (every body lowers
    /// against the same module-wide typing).
    pub(crate) fn foreign_orders_of(&self, sid: ssa::StructId) -> Vec<Vec<u32>> {
        let mut pool = self.anon_stamp_pool.borrow_mut();
        if !pool.orders_noted {
            pool.note_objlit_orders(self.ast, self.expr_types);
        }
        pool.foreign_orders(&self.struct_layouts[sid.0 as usize])
    }

    /// The receivers `Object.keys` / `values` / `entries` box into the
    /// any lane: a property-bag shape, or a struct whose cells can
    /// enumerate in an order other than the layout's, or hold an object
    /// another class lays out (`proofs::crossed`).
    pub(crate) fn own_keys_walk_at_runtime(&self, ty: &Type) -> bool {
        crate::ssa_lower_index::to_object_needs_boxing(ty)
            || self.obj_order_varies(ty)
            || matches!(ty, Type::Obj(sid) if self.keys_vary_sid(*sid))
    }
}
