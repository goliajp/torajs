//! The return value's coercions out of an `any` box into the declared
//! return type, moved out of [`super::coerce`].

use super::coerce::note_ret;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// An `any` value returned through a number, boolean or string return:
/// ToNumber / ToBoolean / ToString at the boundary. `None` when the
/// returned value is not `any` or the return is none of these.
pub(super) fn any_into_scalar_ret(
    ctx: &mut LowerCtx<'_>,
    op: Operand,
    maybe: Option<crate::ast::ExprId>,
    actual: Type,
) -> Option<Operand> {
    // a return is no ToNumber site: an `undefined` the any carries
    // leaves in the F64 slot's own spelling of it, not as NaN
    if actual == Type::Any && ctx.f.ret == Type::F64 {
        note_ret(ctx, maybe);
        return Some(crate::ssa_lower_anyv_number::to_f64_slot(ctx, op));
    }
    if actual == Type::Any && ctx.f.ret == Type::I64 {
        note_ret(ctx, maybe);
        return Some(ctx.coerce_any_to_number(op, ctx.f.ret));
    }
    if actual == Type::Any && ctx.f.ret == Type::Bool {
        note_ret(ctx, maybe);
        // A promoted bool read (`return flags[1]` off a boolean[]
        // global: the index lane boxes Bool elements so OOB can spell
        // undefined) used to flow its Any box RAW into the declared
        // Bool ret slot. The caller then printed the box as if it were
        // 0/1 — true under one build's non-zero test, coincidentally
        // right under another's low-bit test. ToBoolean at the
        // boundary, like the number/Str arms above (a bool box carries
        // no heap payload, so no drop dance).
        let v = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::call(ctx.intrinsics.any_to_bool, vec![op]),
            Type::Bool,
            None,
        );
        return Some(Operand::Value(v));
    }
    if actual == Type::Any && ctx.f.ret == Type::Str {
        note_ret(ctx, maybe);
        // Any-typed value returned where the declared return is Str:
        // `anyv_to_str` materializes (fresh owned; a short-str
        // immediate box would otherwise be deref'd as a Str pointer by
        // the caller — heap results only survived because a cell box
        // IS the raw pointer). The Any box's own stake settles via the
        // box drop.
        //
        // The checker keeps the declared return for an `any` value
        // only where the value's kind is the declared one (the return
        // trace of `num_width::hidden_any`), where a callback's
        // context seeded the return (§7.1.17 is the spec's own step
        // there), or where the function flows into a slot that reads
        // that return; a return that may hand back another kind is
        // retyped `any` and never reaches here.
        //
        // A declared `string | undefined` return is not a ToString
        // site for its own member: running §7.1.17 there spelled
        // `undefined` as the nine-character TEXT, so `g() === undefined`
        // was false and `typeof g()` "string" where bun says undefined.
        // The `_param` kernel is the same ToString with the sentinel
        // short-circuit the let-init and boxed-parameter boundaries
        // already take; the checker types the call `Nullable(String)`,
        // so typeof / eq / print at the call site already take their
        // two-state runtime branch rather than folding.
        let kernel = if ctx.ret_ann_nullable() {
            ctx.intrinsics.any_to_str_slot
        } else {
            ctx.intrinsics.any_to_str_box
        };
        let v = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::call(kernel, vec![op]),
            Type::Str,
            None,
        );
        ctx.emit_drop_value(op, Type::Any);
        // pending-throw propagation: a user toString can throw
        ctx.check_kernel();
        return Some(Operand::Value(v));
    }
    None
}

/// A value returned through a closure return, or an `any` value
/// returned through a heap return type that spells `undefined` with a
/// generic cell. `None` when neither applies.
pub(super) fn any_into_cell_ret(
    ctx: &mut LowerCtx<'_>,
    op: Operand,
    maybe: Option<crate::ast::ExprId>,
    actual: Type,
) -> Option<Operand> {
    // a named function returned through the closure lane answers its fn
    // object (`check_monomorph::any_ret` retags such a return)
    if matches!(ctx.f.ret, Type::Closure(_))
        && let Some(eid) = maybe
        && let Some(cell) =
            crate::ssa_lower_closure_canonical::named_fn_owned_cell(ctx, eid, actual)
    {
        return Some(cell);
    }
    if actual == Type::Any && matches!(ctx.f.ret, Type::Closure(_)) {
        note_ret(ctx, maybe);
        // An Any box crossing a fn-typed return boundary
        // (`effective_ret_ty`'s any-binding upgrade). The kernel
        // passes a Closure cell through with the box's stake riding
        // the pointer, and answers the undefined sentinel for
        // anything else — the call site's undefable-heap guard turns
        // calling THAT into a catchable TypeError (right phase: the
        // return itself never throws). Pre-fix the raw box bits were
        // handed over as a pointer: a cell box happened to work, a
        // number box was a SIGSEGV.
        let v = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::call(ctx.intrinsics.anyv_to_callable_cell, vec![op]),
            ctx.f.ret,
            None,
        );
        return Some(Operand::Value(v));
    }
    if crate::ssa_lower_assign_slot_fit::any_into_heap_slot(ctx.f.ret, actual) {
        // interim-shape-check: drop once no function of a heap return type returns an `any` value;
        // the returned value is owned here, so the throw path releases it
        let ret = ctx.f.ret;
        let slot = crate::ssa_lower_checked_cast::CastSlot::Return;
        if crate::ssa_lower_assign_slot_fit::interim_shape_check(ctx, ret, op, slot, false) {
            ctx.emit_throw_check_owned(None, op, Type::Any);
        }
        return Some(crate::ssa_lower_assign_slot_fit::any_into_pointer_slot(
            ctx, ctx.f.ret, op,
        ));
    }
    None
}
