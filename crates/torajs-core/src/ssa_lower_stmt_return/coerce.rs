//! The return value's boundary coercions, moved out of [`super`].

use super::coerce_any::{any_into_cell_ret, any_into_scalar_ret};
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
    if let Some(v) = any_into_scalar_ret(ctx, op, maybe, actual) {
        return v;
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
    if let Some(v) = any_into_cell_ret(ctx, op, maybe, actual) {
        return v;
    }
    repr_into_ret(ctx, op, maybe, actual)
}

/// The representation change left once no coercion out of an `any`
/// box applies: widen / narrow a number, own a substring, decode an
/// `Array<Any>` into a typed array return.
fn repr_into_ret(
    ctx: &mut LowerCtx<'_>,
    op: Operand,
    maybe: Option<crate::ast::ExprId>,
    actual: Type,
) -> Operand {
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
        // An `Arr<Any>` handed back through a typed `T[]` return. The
        // let-decl lane has converted at this boundary; the return
        // lane did not, so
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
pub(super) fn note_ret(ctx: &LowerCtx<'_>, maybe: Option<crate::ast::ExprId>) {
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
