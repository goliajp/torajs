//! Call-arg admit helpers at the SSA scalar ↔ AnyBox boundary,
//! split from `ssa_lower_any_box.rs` (rotation 185 file-size cut),
//! and the owned box of a view that a consumer only reads.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// A box handed to a consumer that only reads it, with the release it
/// owes ([`LowerCtx::release_read_box`]).
#[must_use]
pub(crate) struct ReadBox {
    pub(crate) op: Operand,
    parked: Option<usize>,
}

impl ReadBox {
    /// Whether the box holds a stake of its own, which
    /// [`LowerCtx::release_read_box`] releases.
    pub(crate) fn holds_stake(&self) -> bool {
        self.parked.is_some()
    }
}

impl<'a> LowerCtx<'a> {
    /// A box that holds a stake of its own, released by the caller
    /// (`emit_drop_value(_, Type::Any)`): a standalone view or any other
    /// heap value by one refcount, an inline or a stack view by a copy.
    /// The rc-neutral box of an inline or a stack view is also a fresh
    /// copy, which a consumer that only reads the box would leak.
    pub(crate) fn box_with_stake(&mut self, val: Operand) -> Operand {
        let (tag, value) = self.box_to_tag_value(val);
        let v = self.f.append_inst(
            self.cur_block,
            InstKind::Call(self.intrinsics.any_box, vec![tag, value]),
            Type::Any,
            None,
        );
        Operand::Value(v)
    }

    /// The box a consumer that only reads it takes of `eid`'s value
    /// `val`. A Substr's box holds its own stake ([`Self::box_with_stake`])
    /// and is parked for the throw paths until [`Self::release_read_box`]
    /// runs after the consumer; every other value boxes as
    /// `box_to_any_from_expr` does, a pure encode with nothing to release.
    pub(crate) fn box_for_read(&mut self, eid: ExprId, val: Operand) -> ReadBox {
        if self.operand_ty(&val) != Type::Substr {
            return ReadBox {
                op: self.box_to_any_from_expr(eid, val),
                parked: None,
            };
        }
        self.box_view_for_read(val)
    }

    /// [`Self::box_for_read`] for an operand with no expression behind
    /// it, boxed as `box_to_any` does.
    pub(crate) fn box_op_for_read(&mut self, val: Operand) -> ReadBox {
        if self.operand_ty(&val) != Type::Substr {
            return ReadBox {
                op: self.box_to_any(val),
                parked: None,
            };
        }
        self.box_view_for_read(val)
    }

    fn box_view_for_read(&mut self, val: Operand) -> ReadBox {
        let op = self.box_with_stake(val);
        let parked = Some(self.push_throw_temp(op, Type::Any));
        ReadBox { op, parked }
    }

    /// The release that pairs with [`Self::box_for_read`], on the normal
    /// path after the consumer.
    pub(crate) fn release_read_box(&mut self, b: ReadBox) {
        if let Some(token) = b.parked {
            self.pop_throw_temp(token);
            self.emit_drop_value(b.op, Type::Any);
        }
    }

    /// RFC 20260707 chunk 626 — call-arg admit station. When the
    /// callee's param slot is `Arr<Any>` and the arg's own SSA type
    /// is a typed array (T-11 container widen at the call boundary),
    /// mark the block's elem kind so the callee's kind-aware
    /// `Arr<Any>` readers can decode the raw layout. No-op when the
    /// arg is already `Arr<Any>` (chain 0), boxed `Any`, or not an
    /// array — `emit_arr_mark_kind` self-gates on the value's type.    ///
    /// Chunk 641 — contextual empty-array-literal call arg. An empty
    /// `[]` has no element to infer from; when the callee's param is
    /// a typed `Arr(T)`, alloc the empty block with the PARAM's
    /// layout (mirror of `lower_let_init_val`'s V3-06 empty-literal
    /// annotation arm) instead of the default `Arr<Any>` — the
    /// checker's `empty_lit_into_arr` admit pairs with this so a
    /// FLAG_ARR_ANY block never lands behind a typed param slot
    /// (raw typed writes into NaN-box slots misdecode, chunk 614
    /// family). Returns None for non-empty / non-array-param shapes;
    /// the caller falls through to the plain `lower_expr`.
    pub(crate) fn try_lower_empty_array_arg(
        &mut self,
        arg: crate::ast::ExprId,
        expected: Option<&Type>,
    ) -> Option<Operand> {
        let Some(Type::Arr(aid)) = expected else {
            return None;
        };
        if !matches!(
            self.ast.get_expr(arg),
            crate::ast::Expr::Array(els) if els.is_empty()
        ) {
            return None;
        }
        let ty = Type::Arr(*aid);
        let alloc_fn = if self.arr_layouts[aid.0 as usize] == Type::Any {
            self.intrinsics.arr_alloc_any
        } else {
            self.intrinsics.arr_alloc
        };
        let v = self.f.append_inst(
            self.cur_block,
            InstKind::Call(alloc_fn, vec![Operand::ConstI64(0)]),
            ty,
            None,
        );
        Some(Operand::Value(v))
    }
}
