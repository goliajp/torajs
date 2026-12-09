//! RFC 20260710-optional-undefined-repr C2b — sentinel-aware
//! `(tag, value)` encoding for possibly-undefined refcounted
//! pointers, split out of `ssa_lower_any_box.rs` (file-size limit).
//! The `box_to_any_from_expr` / `lower_to_tag_value_raw` Nullable
//! arms call through here.

use crate::ssa::{BinOp as SsaBinOp, IPred, InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

impl<'a> LowerCtx<'a> {
    /// RFC 20260710 C2b — sentinel-aware `(tag, value)` encoding for
    /// a possibly-undefined refcounted pointer (Nullable Obj / Arr /
    /// Closure slot value): `tag = 4 + (val == UNDEF_CELL)` lands on
    /// ANY_UNDEF=5 for the sentinel (payload ignored by
    /// `anyv_box_from_pair`) and ANY_HEAP=4 for a live cell (NULL
    /// stays tag 4 — `from_pair` maps a zero heap payload to
    /// ANY_NULL). Pure encoding — no rc traffic, no kind mark; each
    /// caller keeps its arm's own ownership discipline.
    pub(crate) fn heap_slot_tag_value(&mut self, val: Operand) -> (Operand, Operand) {
        let val_ty = self.operand_ty(&val);
        // Each slot type spells undefined with its own cell (a string
        // and a string view each have a shaped one).
        let sentinel = self
            .str_undef_sentinel_for(val_ty)
            .expect("heap_slot_tag_value: a slot type with an undefined cell");
        let is_undef = self.f.append_inst(
            self.cur_block,
            InstKind::ICmp(IPred::Eq, val, sentinel),
            Type::Bool,
            None,
        );
        let undef_ext = self.f.append_inst(
            self.cur_block,
            InstKind::ZExtBoolToI64(Operand::Value(is_undef)),
            Type::I64,
            None,
        );
        let tag = self.f.append_inst(
            self.cur_block,
            InstKind::BinOp(
                SsaBinOp::Add,
                Operand::ConstI64(4),
                Operand::Value(undef_ext),
            ),
            Type::I64,
            None,
        );
        (Operand::Value(tag), val)
    }

    /// [`Self::heap_slot_tag_value`] taken all the way to an `Any`
    /// box — the shape a slot READER wants (RFC 20260710 C2b
    /// readback): ANY_UNDEF at the cell, null at NULL, a heap box
    /// otherwise. The kind mark self-gates on NULL / the sentinel at
    /// runtime. Same rc-neutrality as the pair form.
    pub(crate) fn box_heap_slot_or_undef(&mut self, val: Operand) -> Operand {
        self.emit_arr_mark_kind(&val);
        let (tag, v) = self.heap_slot_tag_value(val);
        let b = self.f.append_inst(
            self.cur_block,
            InstKind::call(self.intrinsics.any_box, vec![tag, v]),
            Type::Any,
            None,
        );
        Operand::Value(b)
    }

    /// The `(tag, value)` of a `Type::Ptr` value that is null or the
    /// generic undefined cell: ANY_UNDEF at the cell, ANY_NULL
    /// otherwise, with a zero payload either way so no consumer of the
    /// pair reads the cell as a heap value. Zero branches:
    /// `tag = 5 * (val == cell)`.
    pub(crate) fn ptr_null_or_undef_pair(&mut self, val: Operand) -> (Operand, Operand) {
        let cell = self
            .str_undef_sentinel_for(Type::Ptr)
            .expect("a Ptr slot spells undefined with the generic cell");
        let is_undef = self.f.append_inst(
            self.cur_block,
            InstKind::ICmp(IPred::Eq, val, cell),
            Type::Bool,
            None,
        );
        let ext = self.f.append_inst(
            self.cur_block,
            InstKind::ZExtBoolToI64(Operand::Value(is_undef)),
            Type::I64,
            None,
        );
        let tag = self.f.append_inst(
            self.cur_block,
            InstKind::BinOp(SsaBinOp::Mul, Operand::ConstI64(5), Operand::Value(ext)),
            Type::I64,
            None,
        );
        (Operand::Value(tag), Operand::ConstI64(0))
    }

    /// Whether `eid` is `undefined` whatever its lowered operand: by the
    /// checker's type (`Void` included: a call that produces no value
    /// produces `undefined`), or by the spelling of an expression the
    /// checker never visited (a parameter's default the for-of protocol
    /// lowers straight at SSA). A local of that name shadows the global.
    pub(crate) fn expr_is_undef(&self, eid: crate::ast::ExprId) -> bool {
        use crate::ast::Expr;
        matches!(
            self.expr_types.get(&eid),
            Some(crate::check::Type::Undefined | crate::check::Type::Void)
        ) || (matches!(self.ast.get_expr(eid), Expr::Ident(n) if n == "undefined")
            && !self.locals.contains_key("undefined"))
            || matches!(self.ast.get_expr(eid), Expr::UndefSlot(_))
    }

    /// Whether `eid`, lowered to an operand of SSA type `val_ty`, is
    /// `undefined` in a shape the operand cannot tell from `null`: the
    /// null pointer both literals lower to, a placeholder of a call that
    /// produces no value, or the sentinel a pointer or string slot
    /// spells `undefined` as (an optional parameter's padded
    /// `Expr::UndefSlot` default). Every store into an any slot (an
    /// array's push, unshift, splice, toSpliced, fill, with, index,
    /// literal and concat; a Map or Set key or value; an object
    /// literal's field; a member assignment) and into an optional
    /// number field asks this before it encodes the operand, so a value
    /// stored as `undefined` reads back as `undefined`.
    pub(crate) fn stores_undef(&self, eid: crate::ast::ExprId, val_ty: Type) -> bool {
        self.expr_is_undef(eid)
            && (matches!(val_ty, Type::Ptr | Type::I64 | Type::Void)
                || crate::ssa_lower_index_undef::has_undef_spelling(val_ty))
    }

    /// The `(tag, value)` a store into an any-lane slot takes for the
    /// value `val` of `eid` when that value may be `undefined` in a shape
    /// its operand type does not say: the null pointer the lowering
    /// spells the literal as, or the generic undefined cell a
    /// pointer-shaped slot holds for it. `None` for every other value.
    /// A heap value answers with the slot's own reference taken.
    pub(crate) fn undef_aware_pair(
        &mut self,
        eid: crate::ast::ExprId,
        val: Operand,
    ) -> Option<(Operand, Operand)> {
        let ty = self.operand_ty(&val);
        if self.stores_undef(eid, ty) {
            return Some((Operand::ConstI64(5), Operand::ConstI64(0)));
        }
        if !crate::ssa_lower_nullable_guard::holds_undef_cell(self, eid, ty) {
            return None;
        }
        if ty.is_refcounted() {
            self.emit_rc_inc(val);
        }
        self.emit_arr_mark_kind(&val);
        Some(self.heap_slot_tag_value(val))
    }
}
