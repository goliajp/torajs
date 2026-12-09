//! The return value's boundary coercions, moved out of [`super`].

use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// Step 4's boundary coercions, lifted out of `lower` to keep it
/// under the 200-line limit (the S8.5 arm was what pushed it over).
/// `maybe` is the returned expression's id, needed by the two arms
/// that consult the source expression rather than only its type.
pub(super) fn coerce_to_ret(
    ctx: &mut LowerCtx,
    op: Operand,
    maybe: Option<crate::ast::ExprId>,
) -> Operand {
    let actual = ctx.operand_ty(&op);
    crate::ast_closure_param_tag::fn_repr::today::bad_edge(ctx, "ret", maybe, ctx.f.ret, actual);
    if ctx.f.ret == Type::Any && actual != Type::Any {
        // Chunk 806 — the expr-aware variant tags an Undefined-
        // typed source ANY_UNDEF; the plain box encoded its
        // ConstPtrNull payload as ANY_NULL, so `return undefined`
        // (and void-call returns) printed `null` at the caller.
        // `lower_return_value` already retained a borrowed heap value;
        // a named function's box takes its own stake on the fn object
        if let Some(eid) = maybe {
            return ctx.box_owned_from_expr(eid, op, false);
        }
        return ctx.box_to_any(op);
    }
    // RFC 20260710 C1 at the RETURN position — a literal `undefined`
    // handed back through a sentinel-capable declared `T | undefined`
    // must arrive as that width's undefined cell, not as the NULL its
    // literal lowers to. The argument position has taken this step
    // since C1; the return did not, so `function u(): string |
    // undefined { return undefined }` answered `typeof` "object" and
    // `u() === undefined` false. Only the written-nullable return
    // takes it: a bare `string` return folds its call sites' typeof to
    // the literal, so putting the sentinel there would make one
    // binding read two ways. A bare return that may hand back a value
    // of another kind is retyped `any` by the checker instead
    // (`check_entry::hidden_any`), and boxes it above.
    if ctx.ret_ann_nullable()
        && let Some(eid) = maybe
        && matches!(
            ctx.expr_types.get(&eid),
            Some(crate::check::Type::Undefined)
        )
        && let Some(sentinel) = ctx.str_undef_sentinel_for(ctx.f.ret)
    {
        return sentinel;
    }
    if let Some(v) = cast_into_ret(ctx, op, maybe) {
        return v;
    }
    // a return is no ToNumber site: an `undefined` the any carries
    // leaves in the F64 slot's own spelling of it, not as NaN
    if actual == Type::Any && ctx.f.ret == Type::F64 {
        note_ret(ctx, maybe);
        return crate::ssa_lower_anyv_number::to_f64_slot(ctx, op);
    }
    if actual == Type::Any && ctx.f.ret == Type::I64 {
        note_ret(ctx, maybe);
        return ctx.coerce_any_to_number(op, ctx.f.ret);
    }
    if crate::ssa_lower_call_arg_conv::heap_into_primitive(ctx.f.ret, actual) {
        // A heap value reaches a primitive return only through
        // `x as any`, which lowers to x's own repr: the checker admits
        // Any into the declared type, and the callback's contextual
        // `=> string` made `"abc".replace(/b/, () => [9, 8] as any)`
        // hand the ARRAY pointer back as a Str (`a` + garbage + `c`).
        // Box it and take the Any arms: ToString / ToNumber /
        // ToBoolean, with the box's stake settled there.
        let boxed = ctx.box_to_any(op);
        return coerce_to_ret(ctx, boxed, None);
    }
    // a named function returned through the closure lane answers its fn
    // object (`check_monomorph::any_ret` retags such a return)
    if matches!(ctx.f.ret, Type::Closure(_))
        && let Some(eid) = maybe
        && let Some(cell) =
            crate::ssa_lower_closure_canonical::named_fn_owned_cell(ctx, eid, actual)
    {
        return cell;
    }
    if actual == Type::Any && matches!(ctx.f.ret, Type::Closure(_)) {
        note_ret(ctx, maybe);
        // 403-03 — an Any box crossing a fn-typed return boundary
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
        return Operand::Value(v);
    }
    if crate::ssa_lower_assign_slot_fit::any_into_heap_slot(ctx.f.ret, actual) {
        // interim-shape-check: drop once no function of a heap return type returns an `any` value;
        // the returned value is owned here, so the throw path releases it
        let ret = ctx.f.ret;
        let slot = crate::ssa_lower_checked_cast::CastSlot::Return;
        if crate::ssa_lower_assign_slot_fit::interim_shape_check(ctx, ret, op, slot, false) {
            ctx.emit_throw_check_owned(None, op, Type::Any);
        }
        return crate::ssa_lower_assign_slot_fit::any_into_pointer_slot(ctx, ctx.f.ret, op);
    }
    if actual == Type::Any && ctx.f.ret == Type::Bool {
        note_ret(ctx, maybe);
        // Cluster-`values` follow-up (rotation 253) — a promoted bool
        // read (`return flags[1]` off a boolean[] global: the index
        // lane boxes Bool elements so OOB can spell undefined) used
        // to flow its Any box RAW into the declared Bool ret slot.
        // The caller then printed the box as if it were 0/1 — true
        // under one build's non-zero test, coincidentally right
        // under another's low-bit test. ToBoolean at the boundary,
        // like the number/Str arms above (a bool box carries no heap
        // payload, so no drop dance).
        let v = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::call(ctx.intrinsics.any_to_bool, vec![op]),
            Type::Bool,
            None,
        );
        return Operand::Value(v);
    }
    if actual == Type::Any && ctx.f.ret == Type::Str {
        note_ret(ctx, maybe);
        // RC-4 — Any-typed value returned where the declared
        // return is Str: `anyv_to_str` materializes (fresh
        // owned; a short-str immediate box would otherwise be
        // deref'd as a Str pointer by the caller — heap results
        // only survived because a cell box IS the raw pointer).
        // The Any box's own stake settles via the box drop.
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
        // Pending-throw propagation — a user toString can throw
        // (0-check audit, rotation 130 L3b).
        ctx.check_kernel();
        return Operand::Value(v);
    }
    if ctx.f.ret == Type::F64 && actual == Type::I64 {
        ctx.coerce_to_f64(op)
    } else if ctx.f.ret == Type::I64 && actual == Type::F64 {
        ctx.coerce_to_i64(op)
    } else if ctx.f.ret == Type::Str && actual == Type::Substr {
        let v = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::call(ctx.intrinsics.substr_to_owned, vec![op]),
            Type::Str,
            None,
        );
        ctx.emit_drop_value(op, Type::Substr);
        Operand::Value(v)
    } else if let (Type::Arr(want_id), Type::Arr(got_id)) = (ctx.f.ret, actual)
        && ctx.arr_layouts[want_id.0 as usize] == Type::Str
        && ctx.arr_layouts[got_id.0 as usize] == Type::Substr
    {
        ctx.materialize_arr_substr_to_str(op, ctx.f.ret)
    } else if let Some(eid) = maybe
        && let (Type::Arr(_), Type::Arr(_) | Type::Any) = (ctx.f.ret, actual)
    {
        // P-SURF S8.5 — an `Arr<Any>` handed back through a typed
        // `T[]` return. The let-decl lane has converted at this
        // boundary since chunk 698; the return lane did not, so
        // `function read(): number[] { return [...gen()] }` gave
        // the caller NaN-box payloads to read as `f64` — silently,
        // since the same spread printed in place is correct. The
        // checker admits the pair through the assignability
        // lattice (`Array` is covariant and `Any` is assignable to
        // anything), which is only sound with the decode the
        // let-decl lane was already paying for.
        arr_into_ret(ctx, eid, op, actual)
    } else {
        any_box_into_layout(ctx, op, actual)
    }
}

/// An `any` value cast into the object return type the program wrote:
/// an assertion of that type casts as the assertion does, keeping an
/// `undefined` it holds; any other value as the return type admits it.
fn cast_into_ret(
    ctx: &mut LowerCtx<'_>,
    op: Operand,
    maybe: Option<crate::ast::ExprId>,
) -> Option<Operand> {
    if let Some(eid) = maybe
        && let Some(ann) = ctx.written_ret_ann()
        && let Some(v) = ctx.cast_asserted_any(eid, ctx.f.ret, op, Some(&ann))
    {
        crate::boundary_census::note_ty("K14", ctx.f.name.as_str(), maybe, ctx.f.ret);
        ctx.emit_drop_value(op, Type::Any);
        return Some(v);
    }
    let v = ctx.cast_returned_obj(op);
    if v.is_some() {
        crate::boundary_census::note_ty("K12", ctx.f.name.as_str(), maybe, ctx.f.ret);
    }
    v
}

/// Note for the boundary census a returned `any` value converted into
/// the declared return type, and whether the checker typed the returned
/// expression `any` (`src-any`) or knew its kind (`src-typed`): the
/// latter only changes the value's representation.
fn note_ret(ctx: &LowerCtx<'_>, maybe: Option<crate::ast::ExprId>) {
    if crate::boundary_census::on() {
        let src = match maybe.and_then(|e| ctx.expr_types.get(&e)) {
            Some(crate::check::Type::Any) => "src-any",
            Some(_) => "src-typed",
            None => "src-unknown",
        };
        let kind = format!("{}/{src}", crate::boundary_census::kind(ctx.f.ret));
        crate::boundary_census::note("C6", ctx.f.name.as_str(), maybe, &kind);
    }
}

/// The decode-copy of an `Array<Any>` into the typed return, or the
/// box as it is when there is nothing to copy. An `any` value meeting
/// an `any`-element return shares its cell; the returned value holds a
/// stake of its own (`lower_return_value` retained a borrowed one), so
/// the throw path releases it whatever the expression's shape.
fn arr_into_ret(
    ctx: &mut LowerCtx<'_>,
    eid: crate::ast::ExprId,
    op: Operand,
    actual: Type,
) -> Operand {
    use crate::ssa_lower_assign_slot_fit::{arr_any_slot_takes_any, share_any_into_arr_any_slot};
    if arr_any_slot_takes_any(ctx, ctx.f.ret, actual) {
        return share_any_into_arr_any_slot(ctx, ctx.f.ret, op, true);
    }
    // a typed array handed back through an `any[]` return keeps its
    // raw-slot layout, as at the let-decl's container widen: its elem
    // kind is marked so the caller's kind-aware readers rebox the slots
    if let (Type::Arr(want), Type::Arr(got)) = (ctx.f.ret, actual)
        && ctx.arr_layouts[want.0 as usize] == Type::Any
        && ctx.arr_layouts[got.0 as usize] != Type::Any
    {
        ctx.emit_arr_mark_kind(&op);
        return op;
    }
    let (v, converted) =
        crate::ssa_lower_stmt_let_decl::maybe_arr_any_to_typed(ctx, ctx.f.ret, eid, op);
    if converted {
        v
    } else {
        any_box_into_layout(ctx, op, actual)
    }
}

/// An `any` box returned through an object or array type keeps its
/// bits, a heap cell's pointer; the `undefined` box answers the
/// type's undefined cell, which the caller's reads test for.
fn any_box_into_layout(ctx: &mut LowerCtx<'_>, op: Operand, actual: Type) -> Operand {
    if actual == Type::Any && matches!(ctx.f.ret, Type::Obj(_) | Type::Arr(_)) {
        note_ret(ctx, None);
        crate::ssa_lower_assign_slot_fit::any_into_pointer_slot(ctx, ctx.f.ret, op)
    } else {
        op
    }
}
