//! The element-store coercion of `a[i] = v` (`coerce_elem_store`),
//! carved out of the parent under the 500-line file discipline when
//! the `(Str, Substr)` arm pushed it to 501 (rotation 468). The table
//! answers what the array slot stores for the value's type, and
//! whether that stored value is a transfer.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_checked_cast::Admits;

impl LowerCtx<'_> {
    /// W4 — align the stored value with the element's width, and
    /// answer whether the slot now takes the value's own reference.
    ///
    /// The reverse width direction (an f64 value into an i64 element)
    /// means the container width analysis missed a write site, and is
    /// loud rather than bit-punned.
    ///
    /// An `any` rhs is the same crossing the binding and the
    /// assignment boundaries decode (`ssa_lower_stmt_let_decl`'s
    /// scalar row, `ssa_lower_assign_ident`'s coercion table). Without
    /// it the NaN-box bits land in the slot and read back as the
    /// element: `a[0] = v` with `v: any` holding 3 answered NaN, and a
    /// member-shaped source answered the raw box.
    ///
    /// An `any` value into an object-layout element of an array the
    /// program annotated (`recv`) is cast into the written element type,
    /// as `push` casts it.
    pub(super) fn coerce_elem_store(
        &mut self,
        elem_ty: Type,
        (recv, value): (ExprId, ExprId),
        v: Operand,
        transfers: bool,
    ) -> (Operand, bool) {
        if let Some(cast) = self.cast_elem_stored_obj(elem_ty, v, value, recv) {
            crate::boundary_census::note_ty("K10", self.f.name.as_str(), Some(value), elem_ty);
            return (cast, true);
        }
        if let Some(cast) = self.checked_cast(
            v,
            elem_ty,
            crate::ssa_lower_checked_cast::CastSlot::Store,
            crate::ssa_lower_checked_cast::CastScope::Inferred,
            Admits::Exact,
        ) {
            self.release_owned_temp(value, &v);
            return (cast, true);
        }
        // `undefined` stored into a typed element: the element type's
        // own spelling of it (the F64 sentinel, a pointer type's undefined
        // cell). The literal lowers to a NULL the F64 lane stored as 0 —
        // `(xs as any)[1] = undefined` read back `0`.
        if matches!(
            self.expr_types.get(&value),
            Some(crate::check::Type::Undefined)
        ) && (elem_ty == Type::F64 || crate::ssa_lower_index_undef::has_undef_spelling(elem_ty))
        {
            let cur = self.cur_block;
            let (undef, _) = crate::ssa_lower_index_undef::oob_undef_value(self, cur, elem_ty);
            return (undef, true);
        }
        match (elem_ty, self.operand_ty(&v)) {
            (Type::F64, Type::I64) => (self.coerce_to_f64(v), transfers),
            (Type::I64, Type::F64) => panic!(
                "ssa-lower: f64 value into i64 array elem — \
                 container width analysis missed this write"
            ),
            (Type::I64 | Type::F64, Type::Any) => {
                crate::boundary_census::note_ty("C7", self.f.name.as_str(), Some(value), elem_ty);
                // ToNumber only READS the box, and the decoded slot is
                // Copy, so the source's own stake needs settling here.
                let n = self.coerce_any_to_number(v, elem_ty);
                self.release_owned_temp(value, &v);
                (n, true)
            }
            (Type::Bool, Type::Any) => (self.settle_scalar_slot(elem_ty, value, v).unwrap(), true),
            (Type::Str, Type::Any) => {
                crate::boundary_census::note_ty("C7", self.f.name.as_str(), Some(value), elem_ty);
                // ToString mints a fresh owned Str — the slot takes
                // exactly that reference, so this is a transfer.
                let s = self.coerce_to_str(v, Type::Any);
                self.release_owned_temp(value, &v);
                (s, true)
            }
            // A substring VIEW into a Str slot is stored as an owned
            // copy — a view does not leave the block that owns its
            // storage (rotation 468; `a[0] = s[1]` read back garbage
            // once the view's parent block went). The fresh copy
            // transfers; a fresh-mint view is released here, a borrow
            // stays with its owner — the push arm's rule.
            (Type::Str, Type::Substr) => {
                let owned = self.f.append_inst(
                    self.cur_block,
                    InstKind::Call(self.intrinsics.substr_to_owned, vec![v]),
                    Type::Str,
                    None,
                );
                if transfers {
                    self.emit_drop_value(v, Type::Substr);
                }
                (Operand::Value(owned), true)
            }
            _ => (v, transfers),
        }
    }
}
