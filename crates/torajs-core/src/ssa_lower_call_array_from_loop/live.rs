//! The map loop of `Array.from(xs, fn)` over a source the mapping
//! function may change.
//!
//! §23.1.2.1 steps the array iterator over `xs` itself, which reads its
//! length at every step (§23.1.5.2.1): a mapping that shortens `xs`
//! ends the walk there, and one that appends to it walks on into the
//! new elements. The loop reads elements off a copy, so it holds `xs`
//! and asks it at every step:
//!
//! - past `xs`'s length now, the walk ends;
//! - past the copy, `xs` grew: the walk copies the elements it has not
//!   reached (`[i, xs.length)`, so an accessor of an index already
//!   walked does not run again) and reserves the product for them.
//!
//! The copy and the source index of its element 0 live in slots, and
//! the product's appends read its buffer off the header, which the
//! reserve may move.

use crate::ssa::{BinOp, BlockId, IPred, InstKind, Operand, Terminator, Type, ValueId};
use crate::ssa_lower::{ARR_LEN_OFF, LowerCtx, PreReserveState};

/// A walk that follows its source.
pub(super) struct LiveWalk {
    /// The source, held for the walk.
    src: Operand,
    src_ty: Type,
    src_tok: usize,
    /// The copy the walk reads.
    copy_slot: ValueId,
    copy_ty: Type,
    copy_tok: Option<usize>,
    /// The source index of the copy's element 0.
    base_slot: ValueId,
}

/// The product the walk appends to: its slot, type and reserve state.
pub(super) struct Product {
    pub(super) slot: ValueId,
    pub(super) ty: Type,
    pub(super) fast: PreReserveState,
}

impl LiveWalk {
    /// Take over the held source `src` and the first copy `copy`.
    pub(super) fn open(ctx: &mut LowerCtx<'_>, src: Operand, copy: ValueId) -> Self {
        let src_ty = ctx.operand_ty(&src);
        let src_tok = ctx.push_throw_temp(src, src_ty);
        let copy_ty = ctx.f.value_type(copy);
        let copy_slot = ctx.alloca(copy_ty, Some("__from_copy"));
        let base_slot = ctx.alloca(Type::I64, Some("__from_base"));
        let cb = ctx.cur_block;
        let store = InstKind::Store(Operand::Value(copy), Operand::Value(copy_slot), 0);
        ctx.f.append_void(cb, store);
        let store = InstKind::Store(Operand::ConstI64(0), Operand::Value(base_slot), 0);
        ctx.f.append_void(cb, store);
        let copy_tok = ctx.push_throw_typed_slot(copy_slot, copy_ty);
        LiveWalk {
            src,
            src_ty,
            src_tok,
            copy_slot,
            copy_ty,
            copy_tok,
            base_slot,
        }
    }

    fn load(&self, ctx: &mut LowerCtx<'_>, ty: Type, at: Operand, off: u64) -> ValueId {
        let cb = ctx.cur_block;
        ctx.f.append_inst(cb, InstKind::Load(ty, at, off), ty, None)
    }

    /// The copy and the index into it that hold the source's element
    /// `i`.
    pub(super) fn element_at(&self, ctx: &mut LowerCtx<'_>, i: ValueId) -> (Operand, Operand) {
        let copy = self.load(ctx, self.copy_ty, Operand::Value(self.copy_slot), 0);
        let base = self.load(ctx, Type::I64, Operand::Value(self.base_slot), 0);
        let k = ctx.bin(
            BinOp::Sub,
            Operand::Value(i),
            Operand::Value(base),
            Type::I64,
        );
        (Operand::Value(copy), k)
    }

    /// The loop header in `header_blk`: out to `after_blk` once `i`
    /// reaches the source's length now, into `body_blk` while the copy
    /// holds index `i`, and through a fresh copy when the source grew
    /// past it.
    pub(super) fn emit_header(
        &self,
        ctx: &mut LowerCtx<'_>,
        (header_blk, body_blk, after_blk): (BlockId, BlockId, BlockId),
        i_slot: ValueId,
        dst: &Product,
    ) {
        ctx.cur_block = header_blk;
        let i = self.load(ctx, Type::I64, Operand::Value(i_slot), 0);
        let len = self.load(ctx, Type::I64, self.src, ARR_LEN_OFF);
        let in_src = ctx.cmp(IPred::Slt, Operand::Value(i), Operand::Value(len));
        let held_blk = ctx.f.add_block();
        let grew_blk = ctx.f.add_block();
        branch(ctx, in_src, held_blk, after_blk);
        ctx.cur_block = held_blk;
        let (copy, k) = self.element_at(ctx, i);
        let copy_len = self.load(ctx, Type::I64, copy, ARR_LEN_OFF);
        let in_copy = ctx.cmp(IPred::Slt, k, Operand::Value(copy_len));
        branch(ctx, in_copy, body_blk, grew_blk);
        ctx.cur_block = grew_blk;
        self.emit_recopy(ctx, i, dst);
        let cb = ctx.cur_block;
        ctx.f.set_term(cb, Terminator::Br(body_blk));
    }

    /// Copy the source from index `i` on, then swap the copy in: the
    /// old copy stays in its slot, and so is released, if taking the
    /// new one throws.
    fn emit_recopy(&self, ctx: &mut LowerCtx<'_>, i: ValueId, dst: &Product) {
        let Type::Arr(src_id) = self.src_ty else {
            unreachable!("a live Array.from source is an array")
        };
        let dst_tok = ctx.push_throw_arr_slot(dst.slot, dst.ty, Some(dst.fast.len_slot));
        let (copy, base) = crate::ssa_lower_call_array_from::copy_array_from(
            ctx,
            self.src,
            src_id,
            Operand::Value(i),
        );
        ctx.unpark_owned_temp(dst_tok);
        let old = self.load(ctx, self.copy_ty, Operand::Value(self.copy_slot), 0);
        let cb = ctx.cur_block;
        ctx.f
            .append_void(cb, InstKind::Store(copy, Operand::Value(self.copy_slot), 0));
        ctx.f
            .append_void(cb, InstKind::Store(base, Operand::Value(self.base_slot), 0));
        ctx.emit_drop_value(Operand::Value(old), self.copy_ty);
        // every append the walk makes lands below the copy's end
        let copy_len = self.load(ctx, Type::I64, copy, ARR_LEN_OFF);
        let end = ctx.bin(BinOp::Add, base, Operand::Value(copy_len), Type::I64);
        let reserve = InstKind::Call(
            ctx.intrinsics.arr_reserve,
            vec![Operand::Value(dst.fast.arr_ptr), end],
        );
        let cb = ctx.cur_block;
        ctx.f.append_inst(cb, reserve, dst.ty, None);
    }

    /// Release the copy and the hold on the source.
    pub(super) fn close(self, ctx: &mut LowerCtx<'_>) {
        if let Some(t) = self.copy_tok {
            ctx.pop_throw_temp(t);
        }
        let copy = self.load(ctx, self.copy_ty, Operand::Value(self.copy_slot), 0);
        ctx.emit_drop_value(Operand::Value(copy), self.copy_ty);
        ctx.pop_throw_temp(self.src_tok);
        ctx.emit_drop_value(self.src, self.src_ty);
    }
}

fn branch(ctx: &mut LowerCtx<'_>, cond: Operand, then_blk: BlockId, else_blk: BlockId) {
    let cb = ctx.cur_block;
    ctx.f.set_term(
        cb,
        Terminator::CondBr {
            cond,
            then_blk,
            else_blk,
        },
    );
}
