//! A plain member's value boxed into its dynobj bucket: the tag picked
//! from the value's static type, or decoded at runtime for the `Any`
//! and `Str` shapes, and the bucket's own reference taken.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type, ValueId};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_dynobj_init_computed::SetLane;
use torajs_wtf8::Wtf8;

impl<'a> LowerCtx<'a> {
    /// Lower one non-special field's value and store it into the
    /// dynobj bucket. The `Any`, `Str` and `Substr` arms complete the
    /// store themselves, so they return early rather than yielding a
    /// `(tag, slot)` pair to the shared tail.
    ///
    /// The bucket takes its own +1 (the refcounted arm's rc_inc / the
    /// Any arm's payload inc) and nothing is consumed, so a borrow-shape
    /// value keeps the source binding's stake and an owned temp releases
    /// its surplus reference after the set.
    pub(crate) fn emit_dynobj_field_value(
        &mut self,
        slot: ValueId,
        fname: &Wtf8,
        fval_eid: ExprId,
        runtime_key: Option<ValueId>,
        fresh: SetLane,
    ) {
        let v_raw = self.lower_expr(fval_eid);
        if let Some(k) = runtime_key {
            self.emit_computed_field_fn_name(fval_eid, &v_raw, k);
        }
        let transfers = self.expr_transfers_ownership(fval_eid);
        let v_ty = self.operand_ty(&v_raw);
        let v_keep = v_raw;
        // `undefined` as the null pointer or a slot's undefined cell
        if let Some((tag, val)) = self.undef_aware_pair(fval_eid, v_raw) {
            self.emit_dynobj_set_for(slot, fname, runtime_key, tag, val, fresh);
            if transfers && v_ty.is_refcounted() {
                self.emit_drop_value(v_keep, v_ty);
            }
            return;
        }
        let (tag, val_op): (i64, Operand) = match v_ty {
            Type::I64 | Type::I32 => (2, v_raw),
            Type::F64 => (3, self.dynobj_bits(InstKind::BitCastF64ToI64(v_raw))),
            Type::Bool => (1, self.dynobj_bits(InstKind::ZExtBoolToI64(v_raw))),
            // Type::Any is itself refcounted, so it must be matched
            // before the `is_refcounted` arm below
            Type::Any => {
                self.emit_dynobj_any_field(slot, fname, runtime_key, v_raw, fresh, transfers);
                return;
            }
            Type::Str => {
                self.emit_dynobj_str_field(slot, fname, runtime_key, v_raw, fresh, transfers);
                return;
            }
            // a view's pair holds a stake of the property's own, a copy
            // where the view's storage is borrowed
            Type::Substr => {
                let (tag, val) = self.substr_into_slot_pair(fval_eid, v_raw);
                self.emit_dynobj_set_for(slot, fname, runtime_key, tag, val, fresh);
                return;
            }
            _ if v_ty.is_refcounted() => self.dynobj_heap_pair(v_raw),
            Type::Ptr => dynobj_ptr_pair(v_raw),
            _ => panic!("ssa-lower: dynobj init unsupported field type {v_ty:?}"),
        };
        self.emit_dynobj_set_for(
            slot,
            fname,
            runtime_key,
            Operand::ConstI64(tag),
            val_op,
            fresh,
        );
        if transfers && v_ty.is_refcounted() {
            self.emit_drop_value(v_keep, v_ty);
        }
    }

    /// The i64 bits of a scalar value, from the conversion `inst`.
    fn dynobj_bits(&mut self, inst: InstKind) -> Operand {
        let bits = self.f.append_inst(self.cur_block, inst, Type::I64, None);
        Operand::Value(bits)
    }

    /// A refcounted value stored as ANY_HEAP, the bucket taking its
    /// own reference.
    fn dynobj_heap_pair(&mut self, v_raw: Operand) -> (i64, Operand) {
        // A typed Array stored into a dynobj bucket is read back
        // through the `any` world (`o.items[1]`), where the elem-kind
        // header picks the slot interpretation — same boundary as the
        // object_lit field store; a raw-i64 array without the mark
        // decodes its cells as NaN-boxes and reads undefined. No-op for
        // non-Arr values.
        self.emit_arr_mark_kind(&v_raw);
        self.emit_rc_inc(v_raw);
        (4, v_raw)
    }

    /// An `Any` value is unboxed so the bucket holds the payload, not
    /// the box: storing the box pointer as ANY_HEAP would make reads
    /// answer the wrapper instead of the heap object, breaking identity
    /// (`{p: inner}.p === inner`) and recursive field access
    /// (`outer.p.x`). The owned unbox takes the bucket's +1 on the
    /// payload in the same call (a separate inc double-counted a
    /// materialized short string).
    fn emit_dynobj_any_field(
        &mut self,
        slot: ValueId,
        fname: &Wtf8,
        runtime_key: Option<ValueId>,
        v_raw: Operand,
        fresh: SetLane,
        transfers: bool,
    ) {
        let tag_v = self.f.append_inst(
            self.cur_block,
            InstKind::Call(self.intrinsics.any_unbox_tag, vec![v_raw]),
            Type::I64,
            None,
        );
        let val_v = self.f.append_inst(
            self.cur_block,
            InstKind::Call(self.intrinsics.any_unbox_value_owned, vec![v_raw]),
            Type::I64,
            None,
        );
        self.emit_dynobj_set_for(
            slot,
            fname,
            runtime_key,
            Operand::Value(tag_v),
            Operand::Value(val_v),
            fresh,
        );
        if transfers {
            self.emit_drop_value(v_raw, Type::Any);
        }
    }

    /// A Str slot decodes its three shapes at runtime (NULL = null /
    /// undefined sentinel / heap Str), so the tag is not static. The
    /// value half takes the bucket's +1 (heap case only).
    fn emit_dynobj_str_field(
        &mut self,
        slot: ValueId,
        fname: &Wtf8,
        runtime_key: Option<ValueId>,
        v_raw: Operand,
        fresh: SetLane,
        transfers: bool,
    ) {
        let tag_v = self.f.append_inst(
            self.cur_block,
            InstKind::Call(self.intrinsics.anyv_str_slot_tag, vec![v_raw]),
            Type::I64,
            None,
        );
        let val_v = self.f.append_inst(
            self.cur_block,
            InstKind::Call(self.intrinsics.anyv_str_slot_value, vec![v_raw]),
            Type::I64,
            None,
        );
        self.emit_dynobj_set_for(
            slot,
            fname,
            runtime_key,
            Operand::Value(tag_v),
            Operand::Value(val_v),
            fresh,
        );
        if transfers {
            self.emit_drop_value(v_raw, Type::Str);
        }
    }
}

/// A non-refcounted Ptr value: the folded `null` constant, or the same
/// `null` arriving through a slot (`var x = null; export { x as default
/// }` reads the local, and the namespace object literal stores what it
/// read). The latter is `box_to_any`'s decision for a non-constant Ptr,
/// and the any-lane readers answer `null` for a null payload. No stake
/// to take: every heap type with an owner has its own refcounted arm,
/// and a nested literal is boxed to Any before reaching here.
fn dynobj_ptr_pair(v_raw: Operand) -> (i64, Operand) {
    if matches!(v_raw, Operand::ConstPtrNull) {
        (0, Operand::ConstI64(0))
    } else {
        (4, v_raw)
    }
}
