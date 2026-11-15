//! A field read through a receiver of an object type the checker noted
//! (`Ast::struct_crossings`), behind the cell's class tag.
//!
//! Such a receiver may hold a cell of another layout, whose field it
//! reads by name ([`super::foreign`]). A cell wearing the tag the
//! receiver's own layout stamps (`plan::sid_tag`), with no field
//! redefined or holding a value of another kind
//! (`FLAG_OBJ_EXOTIC_FIELD`), is laid out as the receiver reads it, so
//! the read takes its slot at the offset. Every other cell (another
//! layout's tag, a dynamic object, the same layout created in another
//! key order, which wears a tag of its own) is read by name. The test
//! needs no mark on the cell: a cell that reached the receiver by any
//! path (a cast that passed it as it is among them) is judged by what
//! it is.
//!
//! Both arms answer the value owned when the slot is `any` or
//! refcounted, as the by-name read does.

use crate::ast::ExprId;
use crate::ssa::{BlockId, IPred, InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;

/// The read of the field `name` (slot at `offset`, type `field_ty`) of
/// `obj_val`, the value of the receiver `obj`, and whether it is owned;
/// `any` when the checker typed the read `any` (the slot's value then
/// answers boxed).
pub(super) fn guarded(
    ctx: &mut LowerCtx<'_>,
    (obj, obj_val): (ExprId, Operand),
    (offset, field_ty): (u64, Type),
    name: &str,
    any: bool,
) -> (Operand, bool) {
    let Type::Obj(sid) = ctx.operand_ty(&obj_val) else {
        return slow(ctx, (obj, obj_val), (offset, field_ty), name, any);
    };
    let tag = crate::ssa_lower_checked_cast::plan::sid_tag(&ctx.plan_tables(), sid);
    let res_ty = if any { Type::Any } else { field_ty };
    let res = ctx.alloca_in_entry(res_ty, Some("__shape_read"));
    let (fast, other, done) = (ctx.f.add_block(), ctx.f.add_block(), ctx.f.add_block());
    let mask = 0xFFFF | (torajs_abi::FLAG_OBJ_EXOTIC_FIELD as u32) << 16;
    let word = load_i32(ctx, obj_val, 4);
    let masked = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::BinOp(crate::ssa::BinOp::And, word, Operand::ConstI32(mask as i32)),
        Type::I32,
        None,
    );
    let obj_tag = Operand::ConstI32(torajs_abi::Tag::Obj as i32);
    let is_obj = ctx.cmp(IPred::Eq, Operand::Value(masked), obj_tag);
    let tagged = ctx.f.add_block();
    cond_br(ctx, is_obj, tagged, other);
    ctx.cur_block = tagged;
    let class_tag = load_i32(ctx, obj_val, crate::ssa_lower::OBJ_CLASS_TAG_OFF);
    let mine = ctx.cmp(IPred::Eq, class_tag, Operand::ConstI32(tag as i32));
    cond_br(ctx, mine, fast, other);

    ctx.cur_block = fast;
    let load = InstKind::Load(field_ty, obj_val, offset);
    let v = Operand::Value(ctx.f.append_inst(fast, load, field_ty, None));
    let v = match any {
        true => crate::ssa_lower_member_obj_field::shadow_read::box_owned(ctx, v, field_ty),
        false => {
            if field_ty == Type::Any || field_ty.is_refcounted() {
                ctx.emit_owned_result_inc(v, field_ty);
            }
            v
        }
    };
    store_br(ctx, v, res, done);

    ctx.cur_block = other;
    let (v, owned) = slow(ctx, (obj, obj_val), (offset, field_ty), name, any);
    store_br(ctx, v, res, done);

    ctx.cur_block = done;
    let load = InstKind::Load(res_ty, Operand::Value(res), 0);
    let v = Operand::Value(ctx.f.append_inst(done, load, res_ty, None));
    (v, owned)
}

/// The by-name read alone.
fn slow(
    ctx: &mut LowerCtx<'_>,
    (obj, obj_val): (ExprId, Operand),
    slot: (u64, Type),
    name: &str,
    any: bool,
) -> (Operand, bool) {
    if any {
        return (super::foreign::view_get(ctx, obj_val, name), true);
    }
    super::foreign::view_read(ctx, obj, obj_val, slot, name)
        .expect("the caller asked the conversion first")
}

fn load_i32(ctx: &mut LowerCtx<'_>, obj_val: Operand, at: u64) -> Operand {
    let load = InstKind::Load(Type::I32, obj_val, at);
    Operand::Value(ctx.f.append_inst(ctx.cur_block, load, Type::I32, None))
}

fn cond_br(ctx: &mut LowerCtx<'_>, cond: Operand, then_blk: BlockId, else_blk: BlockId) {
    let br = Terminator::CondBr {
        cond,
        then_blk,
        else_blk,
    };
    ctx.f.set_term(ctx.cur_block, br);
}

fn store_br(ctx: &mut LowerCtx<'_>, v: Operand, res: crate::ssa::ValueId, done: BlockId) {
    let blk = ctx.cur_block;
    (ctx.f).append_void(blk, InstKind::Store(v, Operand::Value(res), 0));
    ctx.f.set_term(blk, Terminator::Br(done));
}
