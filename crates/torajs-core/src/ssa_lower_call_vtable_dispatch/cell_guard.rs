//! A method call or accessor write whose receiver is lowered as `any` while
//! the call reads it as an object: the slot call loads its vtable from
//! the receiver's header. Only a heap cell has a
//! header to read, so the call tests the receiver first. A cell takes
//! the typed call as before; anything else (a number, a boolean, a
//! short string, `null`, `undefined`) is looked up by name through the
//! any lane, which finds the method on the primitive's prototype after
//! ToObject or throws the TypeError of §13.3.2.1 / §13.3.6.1 EvaluateCall
//! (a nullish base, or no callable value). Its answer crosses back into
//! the call's type checked, so the miss either answers what the
//! language answers or throws; it never reads a word as a pointer.
//!
//! A call whose answer has no checked crossing back (a heap type other
//! than a string) or one of whose arguments has no box of its own stays
//! as it was.

use std::ops::Range;

use crate::ssa::{InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_anyv_inline::{branch, emit_bits, emit_is_cell};

/// How a call that does not find a cell reads its receiver instead.
pub(crate) enum Miss<'a> {
    /// A method call by name, with the argv positions holding the
    /// arguments the source wrote.
    Method(&'a str, Range<usize>),
    /// An accessor write: the any lane's [[Set]] of the key, the value
    /// last in the argv.
    Set(&'a str),
}

/// Whether a value of `ret` comes back from the any lane through a
/// checked crossing (`by_name::answer`), or needs none.
pub(crate) fn answerable(ret: Type) -> bool {
    matches!(
        ret,
        Type::Void | Type::Any | Type::F64 | Type::I64 | Type::Bool | Type::Str
    )
}

/// Whether every operand boxes as it is, borrowed.
pub(crate) fn boxable(ctx: &LowerCtx<'_>, ops: &[Operand]) -> bool {
    ops.iter().all(|op| {
        let ty = ctx.operand_ty(op);
        matches!(
            ty,
            Type::Any | Type::I64 | Type::I32 | Type::F64 | Type::Bool | Type::Ptr
        ) || ty.is_refcounted()
    })
}

/// Whether the call of `ret_ty` over `argv` (receiver first) tests its
/// receiver: the receiver is lowered as `any`, and the miss can be
/// answered.
pub(crate) fn applies(ctx: &LowerCtx<'_>, argv: &[Operand], ret_ty: Type, miss: &Miss) -> bool {
    let Some(recv) = argv.first() else {
        return false;
    };
    if ctx.operand_ty(recv) != Type::Any || !answerable(ret_ty) {
        return false;
    }
    match miss {
        Miss::Method(m, args) => {
            super::by_name::dispatchable(m)
                && args.end <= argv.len()
                && boxable(ctx, &argv[args.clone()])
        }
        Miss::Set(_) => argv.len() >= 2 && boxable(ctx, &argv[argv.len() - 1..]),
    }
}

/// The call `typed` on a receiver `recv` that is a cell, and `miss`
/// on one that is not, joined in `ret_ty`. The miss checks its own
/// throws; the typed call's group goes back to the caller, whose check
/// follows the join.
pub(crate) fn split(
    ctx: &mut LowerCtx<'_>,
    (recv, argv): (Operand, &[Operand]),
    ret_ty: Type,
    miss: &Miss,
    typed: impl FnOnce(&mut LowerCtx<'_>) -> (Operand, crate::ssa::CallGroup),
) -> (Operand, crate::ssa::CallGroup) {
    let slot = (ret_ty != Type::Void).then(|| ctx.alloca_in_entry(ret_ty, None));
    let (hit_blk, miss_blk, join) = (ctx.f.add_block(), ctx.f.add_block(), ctx.f.add_block());
    let bits = emit_bits(ctx, &recv);
    let cell = emit_is_cell(ctx, bits);
    branch(ctx, cell, hit_blk, miss_blk);
    ctx.cur_block = hit_blk;
    let (v, group) = typed(ctx);
    store_and_join(ctx, slot, v, join);
    ctx.cur_block = miss_blk;
    let v = emit_miss(ctx, recv, argv, ret_ty, miss);
    store_and_join(ctx, slot, v, join);
    ctx.cur_block = join;
    let v = match slot {
        Some(s) => {
            let load = InstKind::Load(ret_ty, Operand::Value(s), 0);
            Operand::Value(ctx.f.append_inst(join, load, ret_ty, None))
        }
        None => Operand::ConstPtrNull,
    };
    (v, group)
}

fn store_and_join(
    ctx: &mut LowerCtx<'_>,
    slot: Option<crate::ssa::ValueId>,
    v: Operand,
    join: crate::ssa::BlockId,
) {
    if let Some(s) = slot {
        let store = InstKind::Store(v, Operand::Value(s), 0);
        ctx.f.append_void(ctx.cur_block, store);
    }
    ctx.f.set_term(ctx.cur_block, Terminator::Br(join));
}

fn emit_miss(
    ctx: &mut LowerCtx<'_>,
    recv: Operand,
    argv: &[Operand],
    ret_ty: Type,
    miss: &Miss,
) -> Operand {
    let got = match miss {
        Miss::Method(m, args) => {
            let args = &argv[args.clone()];
            crate::ssa_lower_any_method_call::call_operands_by_name(ctx, recv, m, args)
        }
        Miss::Set(key) => {
            // the member write takes its own reference to a heap value
            let v = argv[argv.len() - 1];
            let ty = ctx.operand_ty(&v);
            ctx.emit_owned_result_inc(v, ty);
            let (tag, val) = ctx.box_to_tag_value(v);
            crate::ssa_lower_assign_member_any::emit_any_member_set(
                ctx, recv, *key, tag, val, &None, false,
            );
            ctx.emit_throw_check(None);
            return Operand::ConstPtrNull;
        }
    };
    match ret_ty {
        Type::Void => {
            ctx.emit_drop_value(Operand::Value(got), Type::Any);
            Operand::ConstPtrNull
        }
        _ => super::by_name::answer(ctx, got, ret_ty),
    }
}
