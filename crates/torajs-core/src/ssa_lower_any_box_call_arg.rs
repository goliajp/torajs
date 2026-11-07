//! Call-arg admit helpers at the SSA scalar ↔ AnyBox boundary,
//! split from `ssa_lower_any_box.rs` (rotation 185 file-size cut).
//! Body is byte-for-byte preserved from the source.

use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

impl<'a> LowerCtx<'a> {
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

    /// An argument of an indirect call (a closure or function pointer)
    /// lowered against the callee's parameter type `expected`: an empty
    /// `[]` with the parameter's layout, an object literal (or an array
    /// of them) pinned to the parameter's declared layout as a direct
    /// call's argument is, so the literal is laid out the way the
    /// callee reads it, annotated as the `i`-th parameter of `callee`,
    /// the checked type of the function value called, says
    /// (`indirect_param_ann`).
    pub(crate) fn lower_indirect_arg(
        &mut self,
        arg: crate::ast::ExprId,
        expected: Option<&Type>,
        (callee, i): (Option<&crate::check::Type>, usize),
    ) -> Operand {
        let param = crate::ssa_lower_object_lit::checked_param(callee, i);
        self.lower_param_arg(arg, expected, param)
    }

    /// [`Self::lower_indirect_arg`] with the parameter's checked type
    /// `param` in hand: a class setter's, which the checker gives its
    /// assignment.
    pub(crate) fn lower_param_arg(
        &mut self,
        arg: crate::ast::ExprId,
        expected: Option<&Type>,
        param: Option<&crate::check::Type>,
    ) -> Operand {
        if let Some(op) = self.try_lower_empty_array_arg(arg, expected) {
            return op;
        }
        if let Some(&slot) = expected
            && self.pins_declared(slot, arg)
        {
            let ann = crate::ssa_lower_object_lit::indirect_param_ann(param);
            self.pin_declared(slot, ann.as_deref(), arg);
        }
        let v = self.lower_expr(arg);
        self.let_declared_obj_layout = None;
        v
    }
}
