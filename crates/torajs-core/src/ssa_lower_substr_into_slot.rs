//! A `Substr` value entering a heap slot.
//!
//! A view's storage need not be its own: an inline view lives in the
//! tail of its split block, a split loop's part and a regex replace
//! walk's match live in the caller's frame, a trim result may sit in a
//! stack buffer. A heap slot outlives all of them, so the value that
//! lands in one is the slot's own: an owned string for a `string` slot
//! (the readers of the layout read the slot as a string), an owned box
//! for an `any` slot. The view the expression produced is then settled
//! the way every other consumer settles it: a fresh view is released,
//! a borrowed one stays with its owner.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

impl LowerCtx<'_> {
    /// `v`, lowered from `eid`, made the own value of a heap slot of
    /// type `slot`. `None` when `v` is not a view or `slot` is neither
    /// a `string` nor an `any` slot; the caller then stores as before.
    /// The answer carries the slot's reference: the caller takes no
    /// share on top of it.
    pub(crate) fn substr_into_slot(
        &mut self,
        eid: ExprId,
        v: Operand,
        slot: Type,
    ) -> Option<Operand> {
        if self.operand_ty(&v) != Type::Substr {
            return None;
        }
        let owned = match slot {
            // the undefined sentinel maps to the string one
            Type::Str => {
                let s = self.f.append_inst(
                    self.cur_block,
                    InstKind::call(self.intrinsics.substr_to_owned, vec![v]),
                    Type::Str,
                    None,
                );
                Operand::Value(s)
            }
            Type::Any => {
                let (tag, val) = self.substr_slot_pair_keep(v);
                let b = self.f.append_inst(
                    self.cur_block,
                    InstKind::call(self.intrinsics.any_box, vec![tag, val]),
                    Type::Any,
                    None,
                );
                Operand::Value(b)
            }
            _ => return None,
        };
        self.settle_substr_source(eid, v);
        Some(owned)
    }

    /// The `(tag, value)` pair of `v`, lowered from `eid`, for a slot
    /// that stores the pair itself (an `any` object's property), the
    /// pair holding the slot's reference.
    pub(crate) fn substr_into_slot_pair(&mut self, eid: ExprId, v: Operand) -> (Operand, Operand) {
        let pair = self.substr_slot_pair_keep(v);
        self.settle_substr_source(eid, v);
        pair
    }

    /// The pair kernels take a stake of their own: one refcount on a
    /// standalone view, a copy of a view whose storage is borrowed.
    fn substr_slot_pair_keep(&mut self, v: Operand) -> (Operand, Operand) {
        let tag = self.f.append_inst(
            self.cur_block,
            InstKind::call(self.intrinsics.anyv_substr_slot_tag, vec![v]),
            Type::I64,
            None,
        );
        let val = self.f.append_inst(
            self.cur_block,
            InstKind::call(self.intrinsics.anyv_substr_slot_value, vec![v]),
            Type::I64,
            None,
        );
        (Operand::Value(tag), Operand::Value(val))
    }

    /// Release the view `eid` produced when the expression handed over
    /// its only reference; a borrowed view stays with its owner.
    fn settle_substr_source(&mut self, eid: ExprId, v: Operand) {
        if self.expr_transfers_ownership(eid) {
            self.emit_drop_value(v, Type::Substr);
        }
    }
}
