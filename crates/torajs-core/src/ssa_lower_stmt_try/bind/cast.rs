//! The typed catch slots that take the thrown value through the checked
//! cast of an annotated slot (`ssa_lower_checked_cast`) rather than a
//! tag test of their own.

use super::ir::append;
use super::raise;
use crate::ssa::{InstKind, Operand, Type, ValueId};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_checked_cast::CastSlot;

/// Whether a slot of `e_ty` takes the thrown value through the checked
/// cast rather than a tag test of its own: an object type other than a
/// declared non-generic class, an array, or a heap family a tag names.
pub(super) fn by_cast(ctx: &LowerCtx, e_ty: Type, ann: &str) -> bool {
    use crate::ssa_lower_checked_cast::plan::cell_tag;
    match e_ty {
        Type::Obj(_) => crate::ssa_lower_instanceof::tags::class_tags_for_catch(ctx, ann).is_none(),
        Type::Arr(_) | Type::Closure(_) => true,
        t => cell_tag(t).is_some(),
    }
}

/// The checked cast of the thrown value into a slot of `e_ty`: boxed,
/// cast as an annotated slot casts an `any` value, the box released on
/// both edges. A slot no cast tests rejects every value.
pub(super) fn take_cast(
    ctx: &mut LowerCtx,
    p: &str,
    (tag, v): (ValueId, ValueId),
    (e_ty, ann): (Type, &str),
) -> Operand {
    let pair = vec![Operand::Value(tag), Operand::Value(v)];
    let boxed = Operand::Value(append(
        ctx,
        InstKind::call(ctx.intrinsics.any_box, pair),
        Type::Any,
    ));
    if matches!(e_ty, Type::Closure(_)) {
        return take_fn(ctx, p, boxed);
    }
    let parked = ctx.push_throw_temp(boxed, Type::Any);
    let out = cast(ctx, boxed, e_ty, ann).unwrap_or_else(|| {
        raise(ctx, p, ann);
        Operand::ConstPtrNull
    });
    ctx.pop_throw_temp(parked);
    // a shared array cell is the box's own pointer: its stake passes
    // to the parameter instead of being released
    if !shares(ctx, e_ty) {
        ctx.emit_drop_value(boxed, Type::Any);
    }
    out
}

/// The array type `e_ty` the parameter `p` binds at: one with boxed
/// elements when its class reaches the any side (`num_width::walk`
/// seeds a written array parameter so), holding the thrown cell itself.
pub(super) fn arr_face(ctx: &mut LowerCtx, p: &str, e_ty: Type) -> Type {
    match e_ty {
        Type::Arr(id)
            if ctx.arr_layouts[id.0 as usize] != Type::Any
                && (ctx.num_f64_slots).slot_escapes_any(&ctx.num_width_local_key(p)) =>
        {
            Type::Arr(crate::ssa_lower::intern_arr_layout(
                ctx.arr_layouts,
                Type::Any,
            ))
        }
        t => t,
    }
}

/// Whether a slot of `e_ty` holds the thrown array cell as it is: an
/// array with boxed elements.
fn shares(ctx: &LowerCtx, e_ty: Type) -> bool {
    crate::ssa_lower_assign_slot_fit::arr_any_slot_takes_any(ctx, e_ty, Type::Any)
}

/// A function slot takes any function object as it is, the check of a
/// function slot an `any` value enters (`checked_cast::check_fn_slot`):
/// no tag tells one face from another, so the parameter's calls go
/// through the boxed entry, which adapts to the stored value's own face.
/// The box is the value the slot holds, as a `let` of a function type
/// holds an `any` initializer.
fn take_fn(ctx: &mut LowerCtx, p: &str, boxed: Operand) -> Operand {
    check_fn(ctx, boxed);
    ctx.variadic_locals.insert(p.to_string());
    boxed
}

/// The TypeError of a function slot for a boxed value that is no
/// function object, routed like any throw out of the catch.
pub(super) fn check_fn(ctx: &mut LowerCtx, boxed: Operand) {
    crate::boundary_census::note("K4", ctx.f.name.as_str(), None, "function");
    let parked = ctx.push_throw_temp(boxed, Type::Any);
    let site = crate::ssa_lower_checked_cast::site_line(CastSlot::Assign, "function");
    let site = Operand::Value(ctx.intern_string_literal(site.as_str()));
    let check = ctx
        .fn_table
        .kernel(crate::ssa_lower_intrinsics_any_cast::CHECK_FN)
        .expect("declared with its kernel");
    let call = InstKind::call(check, vec![boxed, site]);
    ctx.f.append_void(ctx.cur_block, call);
    ctx.emit_throw_check(None);
    ctx.pop_throw_temp(parked);
}

/// The cast's answer, after its throw check; `None` for a slot no cast
/// tests.
fn cast(ctx: &mut LowerCtx, boxed: Operand, e_ty: Type, ann: &str) -> Option<Operand> {
    let slot = CastSlot::Assign;
    let cast = match e_ty {
        Type::Obj(sid) => ctx.checked_cast_obj(boxed, sid, ann, slot),
        Type::Arr(_) if shares(ctx, e_ty) => shared(ctx, boxed, e_ty, ann),
        Type::Arr(_) if ctx.casts_obj_arr_slot(e_ty, ann) => {
            ctx.checked_cast_obj_arr(boxed, e_ty, ann, slot)
        }
        Type::Arr(_) => crate::ssa_lower_assign_slot_fit::arr_slot_takes_any(ctx, e_ty, Type::Any)
            .map(|kind| {
                let fid = ctx
                    .fn_table
                    .kernel("__torajs_arr_from_any_typed")
                    .expect("declared with its kernel");
                let argv = vec![boxed, Operand::ConstI64(kind)];
                Operand::Value(append(ctx, InstKind::call(fid, argv), e_ty))
            }),
        t => crate::ssa_lower_checked_cast::plan::cell_tag(t).map(|tag| {
            let site = crate::ssa_lower_checked_cast::site_line(slot, ann);
            let site = Operand::Value(ctx.intern_string_literal(site.as_str()));
            let argv = vec![boxed, Operand::ConstI64(tag as i64), site];
            Operand::Value(append(
                ctx,
                InstKind::call(ctx.intrinsics.anyv_cast_cell, argv),
                t,
            ))
        }),
    };
    // `checked_cast_obj*` and the shared array check their own; the
    // other two raise through the pending slot like any kernel
    let own_check = shares(ctx, e_ty) || ctx.casts_obj_arr_slot(e_ty, ann);
    if cast.is_some() && !matches!(e_ty, Type::Obj(_)) && !own_check {
        ctx.emit_throw_check(None);
    }
    if cast.is_some() {
        crate::boundary_census::note_ty("K3", ctx.f.name.as_str(), None, e_ty);
    }
    cast
}

/// The thrown array cell itself for a slot `face` with boxed elements,
/// once its elements pass the check of the type `ann` names: an object
/// element through the checked cast of that type, whose copy is then
/// released; a number (of either width), a boolean or a refcounted
/// element by its tag, with nothing built; an `any` element unchecked.
/// Any other element type rejects every value. Each check raises its
/// own TypeError.
fn shared(ctx: &mut LowerCtx, boxed: Operand, face: Type, ann: &str) -> Option<Operand> {
    let orig = crate::ssa_lower_parse_type::parse_type(
        Some(ann),
        ctx.aliases,
        ctx.arr_layouts,
        ctx.fn_sigs,
        ctx.generic_struct_decls,
        ctx.struct_layouts,
        ctx.inst_memo,
    );
    // the face of an `any[]` parameter is its own type; any other is
    // the `Arr<Any>` face of a written element type, which the check
    // reads (the face's own element admits everything)
    let elem = match orig {
        Type::Arr(id) => ctx.arr_layouts[id.0 as usize],
        _ => Type::Any,
    };
    let kernel = if elem == Type::Any {
        None
    } else if ctx.casts_obj_arr_slot(orig, ann) {
        let copy = ctx.checked_cast_obj_arr(boxed, orig, ann, CastSlot::Assign)?;
        ctx.emit_drop_value(copy, orig);
        None
    } else {
        let class = match elem {
            Type::I64 | Type::I32 | Type::F64 => i64::from(torajs_abi::ARR_KIND_F64),
            e => crate::ssa_lower_stmt_let_decl_convert::arr_elem_kind_const(&e)?,
        };
        Some((
            "__torajs_arr_cell_checked_from_any",
            vec![boxed, Operand::ConstI64(class)],
        ))
    };
    let (name, argv) = kernel.unwrap_or(("__torajs_arr_cell_from_any", vec![boxed]));
    let fid = ctx.fn_table.kernel(name).expect("declared with its kernel");
    let cell = append(ctx, InstKind::call(fid, argv), face);
    ctx.emit_throw_check(None);
    Some(Operand::Value(cell))
}
