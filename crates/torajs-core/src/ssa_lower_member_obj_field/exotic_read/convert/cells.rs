//! The crossings that keep the answer as the cell it is: the cell the
//! slot already holds, and an object of any layout behind a class.

use super::{REFUSE, SAME_CELL, call};
use crate::ssa::{IPred, InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// `got` crossing as the cell the slot at `at` of `obj_val` already
/// holds (none when the instance may lay the field out elsewhere).
pub(super) fn same_cell(
    ctx: &mut LowerCtx<'_>,
    (got, field_ty): (Operand, Type),
    (obj_val, at): (Operand, Option<u64>),
    site: Operand,
) -> Operand {
    let slot = match at {
        Some(offset) => {
            let load = InstKind::Load(Type::Ptr, obj_val, offset);
            Operand::Value(ctx.f.append_inst(ctx.cur_block, load, Type::Ptr, None))
        }
        None => Operand::ConstPtrNull,
    };
    let f = ctx
        .fn_table
        .kernel(SAME_CELL)
        .expect("declared with its kernel");
    call(ctx, f, vec![got, slot, site], field_ty)
}

/// `got` read by name through a function-typed field of an instance
/// that may lay the field out elsewhere: a function object (§7.2.3
/// IsCallable, the test a function slot's store makes) crosses as the
/// cell it is, with a stake of its own, so the read is the very function
/// the instance holds; the slot's calls go through the boxed entry.
/// `null` and `undefined` cross as [`same_cell`] spells them, and any
/// other value is the TypeError `site` spells.
pub(super) fn fn_cell(
    ctx: &mut LowerCtx<'_>,
    got: Operand,
    site: Operand,
    field_ty: Type,
) -> Operand {
    use crate::ssa_lower_anyv_inline::{branch, emit_bits, emit_is_cell, store_and_join};
    let res = ctx.alloca_in_entry(field_ty, Some("__fn_cell"));
    let (cell, other, done) = (ctx.f.add_block(), ctx.f.add_block(), ctx.f.add_block());
    let bits = emit_bits(ctx, &got);
    let is_cell = emit_is_cell(ctx, bits);
    branch(ctx, is_cell, cell, other);

    ctx.cur_block = cell;
    let check = ctx
        .fn_table
        .kernel(crate::ssa_lower_intrinsics_any_cast::CHECK_FN)
        .expect("declared with its kernel");
    (ctx.f).append_void(cell, InstKind::call(check, vec![got, site]));
    ctx.emit_throw_check(None);
    let ptr = InstKind::IntToPtr(Operand::Value(bits));
    let p = Operand::Value(ctx.f.append_inst(ctx.cur_block, ptr, field_ty, None));
    ctx.emit_rc_inc(p);
    store_and_join(ctx, p, res, done);

    ctx.cur_block = other;
    let v = same_cell(ctx, (got, field_ty), (Operand::ConstPtrNull, None), site);
    store_and_join(ctx, v, res, done);

    ctx.cur_block = done;
    let load = InstKind::Load(field_ty, Operand::Value(res), 0);
    Operand::Value(ctx.f.append_inst(done, load, field_ty, None))
}

/// `got` as the object it holds, which crosses as it is with a stake of
/// its own (`Conv::AnyCell`): a cell of the object families (an
/// instance or object of any layout, a dynamic object). When `nullish`,
/// `null` and `undefined` cross as the slot spells them; anything else
/// (a primitive, a string or BigInt cell, an array, a function) is the
/// TypeError `site` spells.
pub(super) fn any_cell(
    ctx: &mut LowerCtx<'_>,
    got: Operand,
    nullish: bool,
    site: Operand,
    field_ty: Type,
) -> Operand {
    use crate::ssa_lower_anyv_inline::{branch, emit_bits, emit_is_cell, store_and_join};
    let res = ctx.alloca_in_entry(field_ty, Some("__any_cell"));
    let (cell, object, other, done) = (
        ctx.f.add_block(),
        ctx.f.add_block(),
        ctx.f.add_block(),
        ctx.f.add_block(),
    );
    let bits = emit_bits(ctx, &got);
    let is_cell = emit_is_cell(ctx, bits);
    branch(ctx, is_cell, cell, other);

    ctx.cur_block = cell;
    let ptr = InstKind::IntToPtr(Operand::Value(bits));
    let p = Operand::Value(ctx.f.append_inst(cell, ptr, field_ty, None));
    let is_object = object_family(ctx, p);
    branch(ctx, is_object, object, other);

    ctx.cur_block = object;
    ctx.emit_rc_inc(p);
    store_and_join(ctx, p, res, done);

    ctx.cur_block = other;
    let v = match nullish {
        true => {
            let f = ctx
                .fn_table
                .kernel(SAME_CELL)
                .expect("declared with its kernel");
            call(ctx, f, vec![got, Operand::ConstPtrNull, site], field_ty)
        }
        false => {
            let f = ctx
                .fn_table
                .kernel(REFUSE)
                .expect("declared with its kernel");
            call(ctx, f, vec![got, site], field_ty)
        }
    };
    store_and_join(ctx, v, res, done);

    ctx.cur_block = done;
    let load = InstKind::Load(field_ty, Operand::Value(res), 0);
    Operand::Value(ctx.f.append_inst(done, load, field_ty, None))
}

/// Whether the cell `p`'s header tag is `Obj` or `DynObj`.
fn object_family(ctx: &mut LowerCtx<'_>, p: Operand) -> crate::ssa::ValueId {
    let blk = ctx.cur_block;
    let word = ctx
        .f
        .append_inst(blk, InstKind::Load(Type::I32, p, 4), Type::I32, None);
    let and = InstKind::BinOp(
        crate::ssa::BinOp::And,
        Operand::Value(word),
        Operand::ConstI32(0xFFFF),
    );
    let tag = Operand::Value(ctx.f.append_inst(blk, and, Type::I32, None));
    let is = |ctx: &mut LowerCtx<'_>, t: torajs_abi::Tag| {
        ctx.cmp(IPred::Eq, tag, Operand::ConstI32(t as i32))
    };
    let (obj, dyn_obj) = (
        is(ctx, torajs_abi::Tag::Obj),
        is(ctx, torajs_abi::Tag::DynObj),
    );
    let or = InstKind::BinOp(crate::ssa::BinOp::Or, obj, dyn_obj);
    ctx.f.append_inst(ctx.cur_block, or, Type::Bool, None)
}
