//! A write through a receiver of a class type that may hold an
//! instance of another class laying the field out elsewhere
//! (`LowerCtx::crossed_recv`): the any-lane [[Set]] finds the field by
//! name in the instance's own layout. A heap value the checker
//! admitted into the field goes into that slot
//! (`__torajs_any_member_set_admitted`), where the instance's own typed
//! readers look; the plain lane would keep it in the declared-field
//! shadow, which only by-name readers see.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Kernel, Operand, StructId, Type};
use crate::ssa_lower::LowerCtx;

/// `obj.field = value` with `obj` (the expression `obj_expr`, of the
/// layout `sid`) lowered to `obj_val`.
pub(crate) fn lower_crossed_assign(
    ctx: &mut LowerCtx<'_>,
    (eid, obj_expr): (ExprId, ExprId),
    (obj_val, sid): (Operand, StructId),
    field: &str,
    value: ExprId,
) -> Operand {
    let boxed = ctx.box_to_any(obj_val);
    let v_raw = ctx.lower_expr(value);
    let v_ty = ctx.operand_ty(&v_raw);
    if v_ty == Type::Any
        && let Some(class_tag) = any_arr_slot_tag(ctx, sid, field)
    {
        return lower_any_into_arr_slot(ctx, (eid, value), boxed, field, v_raw, class_tag);
    }
    let heap = v_ty.is_refcounted() && !matches!(v_ty, Type::Str | Type::Substr | Type::Any);
    if !heap || !ctx.crossed_recv(obj_expr, Some(field)) {
        let v = (value, v_raw);
        return super::lower_dynobj_assign_value(ctx, eid, boxed, field, v, &None, false);
    }
    let transfers = ctx.expr_transfers_ownership(value);
    // the slot takes its own +1, as the plain lane's heap arm does
    ctx.emit_arr_mark_kind(&v_raw);
    ctx.emit_rc_inc(v_raw);
    let (tag_op, val_op) = if crate::ssa_lower_nullable_guard::holds_undef_cell(ctx, value, v_ty) {
        ctx.heap_slot_tag_value(v_raw)
    } else {
        (Operand::ConstI64(4), v_raw)
    };
    let key_str = ctx.intern_string_literal(field);
    emit_admitted_set(ctx, boxed, key_str, tag_op, val_op);
    if !transfers {
        ctx.emit_owned_result_inc(v_raw, v_ty);
    }
    ctx.owned_member_reads.insert(eid);
    v_raw
}

/// The class tag an instance of the layout `sid` wears when its field
/// `field` is an `any[]` slot a plain data write may reach, so that an
/// array written there by name can go into the slot: the slot's
/// readers take an array of any element kind, while the plain lane
/// keeps every heap value in the declared-field shadow, which only
/// by-name readers see. `None` when the program declares no such write
/// or the layout has no tag yet (one minted here would be worn by no
/// cell).
fn any_arr_slot_tag(ctx: &LowerCtx<'_>, sid: StructId, field: &str) -> Option<u32> {
    let entry = ctx
        .fn_table
        .contains_key(crate::ssa_lower_intrinsics_any_cast::ARR_SLOT_SET);
    // the plain kernel's hinted names and the private write channel
    // stay on their own kernels
    let plain = field != "length"
        && torajs_rc::any_regexp_prop_id(field).is_none()
        && !field.starts_with("__priv_");
    let any_arr = (ctx.struct_layouts.get(sid.0 as usize)?.iter()).any(|(n, t)| {
        n == field && matches!(t, Type::Arr(id) if ctx.arr_layouts[id.0 as usize] == Type::Any)
    });
    (entry && plain && any_arr)
        .then(|| crate::ssa_lower_checked_cast::plan::known_sid_tag(&ctx.plan_tables(), sid))
        .flatten()
}

/// `obj.field = v` for the `any` value `v` (lowered to `v_raw`) into
/// the `any[]` slot of instances wearing `class_tag`: the entry puts an
/// array into the slot of such an instance and gives anything else, or
/// any other receiver, the plain [[Set]]. Ownership is the plain any
/// lane's: the payload's +1 goes to whichever write runs.
fn lower_any_into_arr_slot(
    ctx: &mut LowerCtx<'_>,
    (eid, value): (ExprId, ExprId),
    boxed: Operand,
    field: &str,
    v_raw: Operand,
    class_tag: u32,
) -> Operand {
    let transfers = ctx.expr_transfers_ownership(value);
    let unbox = |ctx: &mut LowerCtx<'_>, f: Kernel| {
        let call = InstKind::call(f, vec![v_raw]);
        Operand::Value(ctx.f.append_inst(ctx.cur_block, call, Type::I64, None))
    };
    let tag = unbox(ctx, ctx.intrinsics.any_unbox_tag);
    let val = unbox(ctx, ctx.intrinsics.any_unbox_value_owned);
    let key = ctx.intern_string_literal(field);
    let entry = ctx
        .fn_table
        .kernel(crate::ssa_lower_intrinsics_any_cast::ARR_SLOT_SET)
        .expect("declared with its kernel");
    let strict = i64::from(!crate::ssa_lower_set_flavor::cur_fn_is_sloppy(ctx));
    let tail = vec![
        tag,
        val,
        Operand::ConstI64(strict),
        Operand::ConstI64(i64::from(class_tag)),
    ];
    super::member_set::emit_any_member_set_with(ctx, entry, (boxed, &None, false), key, tail);
    if !transfers {
        ctx.emit_owned_result_inc(v_raw, Type::Any);
    }
    ctx.owned_member_reads.insert(eid);
    v_raw
}

/// The admitted write of the heap value `(tag, val)`, its slot's +1
/// taken, under the key `key` through the boxed receiver `boxed`.
pub(crate) fn emit_admitted_set(
    ctx: &mut LowerCtx<'_>,
    boxed: Operand,
    key: crate::ssa::ValueId,
    tag: Operand,
    val: Operand,
) {
    let entry = ctx
        .fn_table
        .kernel(crate::ssa_lower_intrinsics_any_cast::ADMITTED_SET)
        .expect("declared with its kernel");
    // the entry's last operand is the goal (a refusal throws when it is
    // non-zero), where the ordinary kernels take a hint
    let strict = i64::from(!crate::ssa_lower_set_flavor::cur_fn_is_sloppy(ctx));
    super::emit_any_member_set_dyn(ctx, entry, boxed, key, strict, tag, val, &None, false);
}

/// Whether a heap value of the type `v_ty` written through an `any`
/// receiver into the private field `field` fits the field's slot in
/// every receiver the brand gate lets through: the one class its
/// mangled name names declares the field with that slot type, and the
/// receivers carrying the brand are instances of that class or of a
/// subclass, which lays the field out alike. Such a write takes
/// [`PRIV_ADMITTED_SET`]; the plain private write keeps a heap value in
/// the declared-field shadow, where the typed readers of the slot
/// refuse it.
///
/// [`PRIV_ADMITTED_SET`]: crate::ssa_lower_intrinsics_any_cast::PRIV_ADMITTED_SET
pub(crate) fn private_slot_of_type(ctx: &LowerCtx<'_>, field: &str, v_ty: Type) -> bool {
    let Some(rest) = field.strip_prefix("__priv_") else {
        return false;
    };
    let mut owners = ctx.ast.class_private_scopes.iter().filter(|(cls, names)| {
        rest.strip_prefix(cls.as_str())
            .and_then(|r| r.strip_prefix("__"))
            .is_some_and(|raw| names.contains(raw))
    });
    let (Some((cls, _)), None) = (owners.next(), owners.next()) else {
        return false;
    };
    let Some(Type::Obj(sid)) = ctx.aliases.get(cls) else {
        return false;
    };
    (ctx.struct_layouts.get(sid.0 as usize))
        .and_then(|layout| layout.iter().find(|(n, _)| n == field))
        .is_some_and(|(_, t)| *t == v_ty)
        && ctx
            .fn_table
            .contains_key(crate::ssa_lower_intrinsics_any_cast::PRIV_ADMITTED_SET)
}
