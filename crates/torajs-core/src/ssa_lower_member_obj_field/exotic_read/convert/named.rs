//! A heap field read by name: the answer kept as the field's own cell
//! when it is one, so that it keeps its identity.

use crate::ssa::{IPred, InstKind, Module, Operand, Terminator, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// `(any, instance, name, family) -> owned ptr or NULL`: the answer as
/// the field's own cell, when it is one (`named_cell.rs` in the any
/// value crate says when).
const NAMED_CELL: &str = "__torajs_obj_field_named_cell";

pub(super) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    declare_intrinsic(
        module,
        fn_table,
        NAMED_CELL,
        &[Type::Any, Type::Ptr, Type::Str, Type::I64],
        Type::Ptr,
    );
}

/// A heap field read by name (`at` is `None`): the answer `got` as the
/// field's own cell when it is one, which keeps its identity, else
/// `slow`'s crossing of it. A read at an offset is `slow`'s alone.
pub(super) fn named_or(
    ctx: &mut LowerCtx<'_>,
    (got, field_ty): (Operand, Type),
    (obj_val, at): (Operand, Option<u64>),
    name: &str,
    slow: impl FnOnce(&mut LowerCtx<'_>) -> Operand,
) -> Operand {
    let Some(want) = at.is_none().then(|| family(ctx, field_ty)).flatten() else {
        return slow(ctx);
    };
    let res = ctx.alloca_in_entry(field_ty, Some("__named_cell"));
    let key = Operand::Value(ctx.intern_string_literal(name));
    let args = vec![got, obj_val, key, Operand::ConstI64(want as i64)];
    let call = InstKind::Call(
        ctx.fn_table
            .kernel(NAMED_CELL)
            .expect("declared with its kernel")
            .into(),
        args,
    );
    let cell = Operand::Value(ctx.f.append_inst(ctx.cur_block, call, field_ty, None));
    let hit = ctx.cmp(IPred::Ne, cell, Operand::ConstPtrNull);
    let (own, other, done) = (ctx.f.add_block(), ctx.f.add_block(), ctx.f.add_block());
    let (cond, then_blk, else_blk) = (hit, own, other);
    let br = Terminator::CondBr {
        cond,
        then_blk,
        else_blk,
    };
    ctx.f.set_term(ctx.cur_block, br);
    let mut slow = Some(slow);
    for (blk, v) in [(own, Some(cell)), (other, None)] {
        ctx.cur_block = blk;
        let v = match v {
            Some(v) => v,
            None => slow.take().expect("the other arm runs it once")(ctx),
        };
        ctx.f
            .append_void(ctx.cur_block, InstKind::Store(v, Operand::Value(res), 0));
        ctx.f.set_term(ctx.cur_block, Terminator::Br(done));
    }
    ctx.cur_block = done;
    let load = InstKind::Load(field_ty, Operand::Value(res), 0);
    Operand::Value(ctx.f.append_inst(done, load, field_ty, None))
}

/// The family word the by-name read of a field of type `ty` tests a
/// value against (`named_cell.rs` spells it): the heap tag every cell of
/// the type wears, with an array's element kind or the tag of a class
/// laid out as an object's layout. An `any[]` field asks for no kind:
/// its readers take an array of any element kind, as the typed lane's
/// stores into such a slot already hand them.
fn family(ctx: &LowerCtx<'_>, ty: Type) -> Option<u64> {
    use torajs_rc::{FAMILY_CLASS_SHIFT, FAMILY_KIND_SHIFT, Tag};
    Some(match ty {
        Type::Arr(id) if ctx.arr_layouts[id.0 as usize] == Type::Any => Tag::Arr as u64,
        Type::Arr(id) => {
            let elem = ctx.arr_layouts[id.0 as usize];
            let kind = crate::ssa_lower_stmt_let_decl_convert::arr_elem_kind_const(&elem)?;
            Tag::Arr as u64 | (kind as u64) << FAMILY_KIND_SHIFT
        }
        Type::Obj(sid) => {
            let class = crate::ssa_lower_checked_cast::plan::sid_tag(&ctx.plan_tables(), sid);
            Tag::Obj as u64 | (class as u64) << FAMILY_CLASS_SHIFT
        }
        Type::MapIter => Tag::MapIter as u64,
        Type::ArrIter => Tag::ArrIter as u64,
        t => crate::ssa_lower_checked_cast::plan::cell_tag(t).map_or(0, |tag| tag as u64),
    })
}
