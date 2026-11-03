//! A spread literal whose source may hold an object laid out otherwise
//! than its type (`LowerCtx::open_spread_lit`): §7.3.25 copies that
//! object's own keys in its own order, extra ones included, so the
//! literal is rebuilt by the run-time walk from the struct the typed
//! lowering made. Its receivers read it by name.

use super::order::SpreadSrc;
use crate::ast::{ExprId, PropKey};
use crate::check_type_of_object_lit::accessor_slot;
use crate::ssa::{InstKind, Operand, StructId, Type};
use crate::ssa_lower::{LowerCtx, OBJ_HEADER_SIZE};
use crate::ssa_lower_dynobj_init_computed::SetLane;

/// The object the run-time walk builds for the literal `entries`, in
/// creation order: each spread runs CopyDataProperties on its source,
/// each accessor is defined from its face, each plain member takes the
/// value `cell` (the typed literal, of layout `sid`) holds for it. Releases `cell`; answers the object
/// owned, as a value of the literal's type.
pub(super) fn rebuild(
    ctx: &mut LowerCtx<'_>,
    (cell, sid): (Operand, StructId),
    entries: &[(PropKey, ExprId)],
    srcs: &[SpreadSrc],
) -> Operand {
    let obj_ty = Type::Obj(sid);
    let held = ctx.push_throw_temp(cell, obj_ty);
    let fresh = InstKind::Call(ctx.intrinsics.dynobj_alloc, Vec::new());
    let dynobj = ctx.f.append_inst(ctx.cur_block, fresh, Type::Ptr, None);
    let slot = ctx.alloca(Type::Ptr, Some("__open_spread_slot"));
    let store = InstKind::Store(Operand::Value(dynobj), Operand::Value(slot), 0);
    ctx.f.append_void(ctx.cur_block, store);
    let park = ctx.push_throw_slot(slot);
    let layout = ctx.struct_layouts[sid.0 as usize].clone();
    for (idx, (name, _)) in entries.iter().enumerate() {
        if let Some(s) = srcs.iter().find(|s| s.entry == idx) {
            copy_source(ctx, slot, s);
        } else if let Some((face, prop)) = accessor_slot(name.as_wtf8()) {
            define_accessor(ctx, slot, prop, (face, entries[idx].1));
        } else if let Some(i) = layout.iter().position(|(k, _)| k == name) {
            let off = OBJ_HEADER_SIZE + i as u64 * 8;
            set_member(ctx, slot, name, (cell, off, layout[i].1));
        }
    }
    ctx.pop_throw_temp(park);
    ctx.pop_throw_temp(held);
    ctx.emit_drop_value(cell, obj_ty);
    // the live pointer (a set may have moved the block), as a value of
    // the literal's type
    let out = InstKind::Load(obj_ty, Operand::Value(slot), 0);
    Operand::Value(ctx.f.append_inst(ctx.cur_block, out, obj_ty, None))
}

/// The accessor `prop` of the object in `slot`, its getter or setter
/// (`face` is the slot prefix) the function `eid` spells.
fn define_accessor(
    ctx: &mut LowerCtx<'_>,
    slot: crate::ssa::ValueId,
    prop: &torajs_wtf8::Wtf8,
    (face, eid): (&str, ExprId),
) {
    let get = face == "__getter_";
    let key = crate::ssa_lower_object_define::DefineKey::Name(prop);
    let (g, s) = if get {
        (Some(eid), None)
    } else {
        (None, Some(eid))
    };
    let t = Some(true);
    crate::ssa_lower_accessor::emit_accessor_define_into(ctx, slot, &key, g, s, t, t, true);
}

/// CopyDataProperties of the spread source `s` into the object in
/// `slot`, its excluded keys skipped before their [[Get]].
fn copy_source(ctx: &mut LowerCtx<'_>, slot: crate::ssa::ValueId, s: &SpreadSrc) {
    let src = ctx.box_to_any(s.op);
    let excluded = match s.omit.is_empty() {
        true => Operand::ConstPtrNull,
        false => {
            let names: Vec<String> = s.omit.iter().map(|k| k.lossy().into_owned()).collect();
            Operand::Value(ctx.intern_string_literal(&names.join(",")))
        }
    };
    let call = InstKind::Call(
        ctx.intrinsics.dynobj_spread_from,
        vec![Operand::Value(slot), src, excluded],
    );
    ctx.f.append_void(ctx.cur_block, call);
    ctx.emit_throw_check(None);
}

/// The member `name` of the object in `slot`, set to the value the
/// typed literal `cell` holds at `off` (a slot of type `ty`).
fn set_member(
    ctx: &mut LowerCtx<'_>,
    slot: crate::ssa::ValueId,
    name: &PropKey,
    (cell, off, ty): (Operand, u64, Type),
) {
    let load = InstKind::Load(ty, cell, off);
    let v = Operand::Value(ctx.f.append_inst(ctx.cur_block, load, ty, None));
    let (tag, val) = match ty {
        Type::Str => (
            ctx.intrinsics.anyv_str_slot_tag,
            ctx.intrinsics.anyv_str_slot_value,
        ),
        _ => (
            ctx.intrinsics.any_unbox_tag,
            ctx.intrinsics.any_unbox_value_owned,
        ),
    };
    let v = match ty {
        Type::Str | Type::Any => v,
        Type::F64 => ctx.box_f64_or_undef(v),
        _ => ctx.box_to_any(v),
    };
    let tag = ctx
        .f
        .append_inst(ctx.cur_block, InstKind::Call(tag, vec![v]), Type::I64, None);
    let val = ctx
        .f
        .append_inst(ctx.cur_block, InstKind::Call(val, vec![v]), Type::I64, None);
    let (tag, val) = (Operand::Value(tag), Operand::Value(val));
    ctx.emit_dynobj_set(slot, name.as_wtf8(), tag, val, SetLane::General);
}
