//! `let x: any = { f1: v1, f2: v2 }` lowering: a dynobj allocated via
//! `__torajs_dynobj_alloc()`, each field boxed with the `Any`-box tag
//! scheme (I64/I32=2, F64=3 via bitcast, Bool=1 via zext, ANY_HEAP=4
//! for refcounted types) and set under its interned name. `Type::Any`
//! field values are unboxed so the bucket holds the payload, not the
//! box, and takes its own +1 on it (`{p: inner}.p === inner` identity
//! and recursive field access `outer.p.x`).

mod accessor;
mod field_value;
mod member;

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type, ValueId};
use crate::ssa_lower::LowerCtx;

impl<'a> LowerCtx<'a> {
    /// The live dynobj pointer — a fresh Load off the shared init
    /// slot (never cache a pre-set pointer across a set: resize
    /// frees the old block).
    pub(crate) fn load_dynobj(&mut self, slot: ValueId) -> ValueId {
        self.f.append_inst(
            self.cur_block,
            InstKind::Load(Type::Ptr, Operand::Value(slot), 0),
            Type::Ptr,
            None,
        )
    }

    /// Allocate a dynobj via `__torajs_dynobj_alloc()`, populate each
    /// field via `dynobj_set`, and answer the live dynobj pointer.
    /// Subsequent `x.foo` reads / writes route through the dynobj
    /// substrate. Empty `{}` produces a zero-entry dynobj (header and
    /// initial bucket array, no entries).
    pub(crate) fn lower_dynobj_init(&mut self, eid: ExprId) -> Operand {
        let fields = match self.ast.get_expr(eid).clone() {
            Expr::ObjectLit { fields } => fields,
            _ => panic!("lower_dynobj_init called on non-ObjectLit"),
        };
        crate::check_assignable::lit_pin::built(eid, false);
        // Allocate the dynobj + the single relocation slot every
        // per-field set shares (see `emit_dynobj_set`).
        let dynobj = self.f.append_inst(
            self.cur_block,
            InstKind::Call(self.intrinsics.dynobj_alloc, Vec::new()),
            Type::Ptr,
            None,
        );
        let lanes = self.objlit_set_lanes(&fields);
        let slot = self.alloca(Type::Ptr, Some("__dynobj_init_slot"));
        self.f.append_void(
            self.cur_block,
            InstKind::Store(Operand::Value(dynobj), Operand::Value(slot), 0),
        );
        // the fresh dynobj owns every field set so far and nothing owns
        // it until the literal answers: park the relocation slot so a
        // throw inside a later field's lower drops the live block and
        // the fields already in it
        let park = self.push_throw_slot(slot);
        for ((fname, fval_eid), fresh) in fields.into_iter().zip(lanes) {
            self.lower_dynobj_member(slot, fname, fval_eid, fresh);
        }
        self.pop_throw_temp(park);
        // The live pointer — a set may have relocated the block.
        let out = self.load_dynobj(slot);
        Operand::Value(out)
    }
}
