//! `Type::Obj(sid)` drop sequence — the inline `if (val != null) {
//! if (--rc == 0) { walk_fields; free } }` with the V3-05
//! self-referential guard and the T-26 cycle-collector hooks, behind
//! the tag test of `tag_gate`. The parent keeps the per-type dispatch
//! and the shared `nullish_skip_cond`.

use crate::ssa::{BinOp as SsaBinOp, BlockId, IPred, InstKind, Operand, Terminator, Type, ValueId};
use crate::ssa::{GlobalTarget, RuntimeStatic};
use crate::ssa_lower::{LowerCtx, OBJ_HEADER_SIZE, OBJ_PROPS_OFF};

use super::nullish_skip_cond;

/// `Type::Obj(sid)` drop — inline `if (val != null) { if (--rc == 0)
/// { walk_fields; free } }` with the V3-05 self-referential guard
/// (recursive same-sid children route through `value_drop_heap`) and
/// the T-26 cycle-collector hooks. A class instance and an object
/// literal take the same hooks: either can sit on a cycle (through a
/// field or its expando bag) and either can be a weak target.
pub(super) fn emit_drop_obj(ctx: &mut LowerCtx, val: Operand, sid: crate::ssa::StructId) {
    // a deferred generic instantiation has no layout to walk yet
    if ctx.drop_inline_stack.contains(&sid.0) || ctx.inst_memo.is_deferred(sid) {
        ctx.f.append_void(
            ctx.cur_block,
            InstKind::call(ctx.intrinsics.value_drop_heap, vec![val]),
        );
        return;
    }
    ctx.drop_inline_stack.insert(sid.0);
    let layout = ctx.struct_layouts[sid.0 as usize].clone();
    let dec_blk = ctx.f.add_block();
    let walk_blk = ctx.f.add_block();
    let after = ctx.f.add_block();
    let skip_check = nullish_skip_cond(ctx, &val);
    let gate_blk = ctx.f.add_block();
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond: skip_check,
            then_blk: after,
            else_blk: gate_blk,
        },
    );
    ctx.cur_block = gate_blk;
    super::tag_gate::emit(ctx, val, dec_blk, after);
    ctx.cur_block = dec_blk;
    let rc_new = ctx.emit_rc_dec_inline(val);
    let is_zero = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ICmp(IPred::Eq, rc_new, Operand::ConstI32(0)),
        Type::Bool,
        None,
    );
    let buffer_blk = ctx.f.add_block();
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond: Operand::Value(is_zero),
            then_blk: walk_blk,
            else_blk: buffer_blk,
        },
    );
    ctx.cur_block = buffer_blk;
    // A cell whose fields reach no object can only sit on a cycle
    // through its expando sidecar; with that NULL too it is a leaf and
    // never a candidate root, so the buffer call is skipped inline. A
    // class instance with a string field calls the buffer instead,
    // which refuses a bagless cell of a leaf row itself: one call in
    // place of the load, the test and the call (`drop_proofs` drops it
    // where no cell of the sid can get a bag).
    let leaf = layout.iter().all(|(_, fty)| field_reaches_no_object(*fty));
    let scalars_only = layout.iter().all(|(_, fty)| fty.is_copy());
    if leaf && (scalars_only || !is_class_sid(ctx, sid)) {
        let props_val = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::Load(Type::Ptr, val, OBJ_PROPS_OFF),
            Type::Ptr,
            None,
        );
        // r502 — a link seam (`__torajs_obj_buffer_slow`, default =
        // `__torajs_cycle_buffer`) guarded on the bag's one attach
        // entry: no attach live, no bag, no cycle to buffer.
        emit_if_nonnull_call_arg(ctx, props_val, ctx.intrinsics.obj_buffer_slow, val);
    } else {
        ctx.f.append_void(
            ctx.cur_block,
            InstKind::call(ctx.intrinsics.cycle_buffer, vec![val]),
        );
    }
    ctx.f.set_term(ctx.cur_block, Terminator::Br(after));
    ctx.cur_block = walk_blk;
    emit_weak_notice(ctx, val);
    for (i, (_, fty)) in layout.iter().enumerate() {
        if fty.is_copy() {
            continue;
        }
        let offset = OBJ_HEADER_SIZE + i as u64 * 8;
        let field_val =
            ctx.f
                .append_inst(ctx.cur_block, InstKind::Load(*fty, val, offset), *fty, None);
        ctx.emit_drop_value(Operand::Value(field_val), *fty);
    }
    // Props dynobj @ +24 (RFC 20260714-struct-dynamic-props blade 1)
    // — release the lazily-allocated expando shadow. value_drop_heap
    // is NULL-safe, so the common no-expando case costs one load and
    // an immediately-returning call (the cycle walker's per-child
    // convention, torajs-cycle/obj_drop.rs).
    //
    // Rotation 470 — both the expando release and the cycle-buffer
    // scrub are gated inline on the bit that decides them (a NULL
    // sidecar / a clear FLAG_BUFFERED), so the common instance —
    // never expanded, never buffered — makes neither call.
    let props_val = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::Ptr, val, OBJ_PROPS_OFF),
        Type::Ptr,
        None,
    );
    // r502 — the bag release is a link seam (`__torajs_obj_props_
    // drop_slow`, default = the generic value drop of the bag) guarded
    // on the bag's one attach entry.
    emit_if_nonnull_call_arg(ctx, props_val, ctx.intrinsics.obj_props_drop_slow, val);
    emit_defer_free_if_buffered(ctx, val, after);
    // The static layout sizes the free only if no wider cell can sit
    // in this slot, which takes the whole module's layouts to say:
    // the sid rides along as a third operand and
    // `ssa_lower_pass_2_5::cell_size` decides once lowering is done.
    let obj_block_size = OBJ_HEADER_SIZE + (layout.len() as u64) * 8;
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::call(
            ctx.intrinsics.obj_drop_sized,
            vec![
                val,
                Operand::ConstI64(obj_block_size as i64),
                Operand::ConstI64(sid.0 as i64),
            ],
        ),
    );
    ctx.f.set_term(ctx.cur_block, Terminator::Br(after));
    ctx.cur_block = after;
    ctx.drop_inline_stack.remove(&sid.0);
}

/// Any object can be a WeakRef / WeakMap / FinalizationRegistry
/// target, an anonymous literal as much as a class instance. Notify
/// the registry only while something is observing: read the
/// live-observer count `torajs-rc` exports (the same gate its own
/// `dec_ref` applies) instead of paying a cross-archive call per dying
/// cell in a program that never observes one. Leaves `cur_block` on
/// the join.
fn emit_weak_notice(ctx: &mut LowerCtx, val: Operand) {
    let dying = ctx.intrinsics.weakref_target_dying;
    ctx.cur_block = emit_weak_notice_at(ctx.f, ctx.cur_block, val, dying);
}

/// [`emit_weak_notice`] into `blk` of `f`, for a release written
/// outside a lowering context (a closure's synthesized env drop).
/// Answers the join.
pub(crate) fn emit_weak_notice_at(
    f: &mut crate::ssa::Function,
    blk: BlockId,
    val: Operand,
    dying: crate::ssa::Kernel,
) -> BlockId {
    let active_ptr = f.append_inst(
        blk,
        InstKind::GlobalRef(GlobalTarget::Runtime(RuntimeStatic::WeakrefActive)),
        Type::Ptr,
        None,
    );
    let active = f.append_inst(
        blk,
        InstKind::Load(Type::I64, Operand::Value(active_ptr), 0),
        Type::I64,
        None,
    );
    let observed = f.append_inst(
        blk,
        InstKind::ICmp(IPred::Ne, Operand::Value(active), Operand::ConstI64(0)),
        Type::Bool,
        None,
    );
    let notify_blk = f.add_block();
    let cont_blk = f.add_block();
    f.set_term(
        blk,
        Terminator::CondBr {
            cond: Operand::Value(observed),
            then_blk: notify_blk,
            else_blk: cont_blk,
        },
    );
    f.append_void(notify_blk, InstKind::call(dying, vec![val]));
    f.set_term(notify_blk, Terminator::Br(cont_blk));
    cont_blk
}

/// A class's own sid, or one its factory stamps a class tag onto.
fn is_class_sid(ctx: &LowerCtx, sid: crate::ssa::StructId) -> bool {
    ctx.ast
        .class_parents
        .keys()
        .any(|cn| matches!(ctx.aliases.get(cn), Some(Type::Obj(s)) if s.0 == sid.0))
        || ctx.anon_stamp_pool.borrow().is_class_minted(sid)
}

/// A field of this type holds no reference to anything that can
/// lead back to the cell holding it: a scalar, or a string / substring
/// / bigint cell, which references no object.
pub(crate) fn field_reaches_no_object(fty: Type) -> bool {
    fty.is_copy() || matches!(fty, Type::Str | Type::Substr | Type::BigInt)
}

/// A cell the cycle collector holds as a candidate root (a class
/// instance or an object literal) stays allocated: coloured black with
/// rc 0, the next collect's root walk frees it, so the buffer entry
/// leaves in O(1) and this path makes no call. Only `cycle_buffer` sets
/// FLAG_BUFFERED, so an unbuffered cell pays one load. Leaves
/// `cur_block` on the free leg.
fn emit_defer_free_if_buffered(ctx: &mut LowerCtx, hdr: Operand, after: BlockId) {
    let word = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::I32, hdr, 4),
        Type::I32,
        None,
    );
    let buffered = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::BinOp(
            SsaBinOp::And,
            Operand::Value(word),
            Operand::ConstI32(((torajs_abi::FLAG_BUFFERED as u32) << 16) as i32),
        ),
        Type::I32,
        None,
    );
    let is_buffered = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ICmp(IPred::Ne, Operand::Value(buffered), Operand::ConstI32(0)),
        Type::Bool,
        None,
    );
    let defer_blk = ctx.f.add_block();
    let free_blk = ctx.f.add_block();
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond: Operand::Value(is_buffered),
            then_blk: defer_blk,
            else_blk: free_blk,
        },
    );
    let black = ctx.f.append_inst(
        defer_blk,
        InstKind::BinOp(
            SsaBinOp::And,
            Operand::Value(word),
            Operand::ConstI32(!((torajs_abi::COLOR_MASK as u32) << 16) as i32),
        ),
        Type::I32,
        None,
    );
    ctx.f
        .append_void(defer_blk, InstKind::Store(Operand::Value(black), hdr, 4));
    ctx.f.set_term(defer_blk, Terminator::Br(after));
    ctx.cur_block = free_blk;
}

/// `if (ptr != NULL) fid(ptr)` — leaves `cur_block` on the join.
/// `if (ptr != NULL) fid(arg)` — leaves `cur_block` on the join.
fn emit_if_nonnull_call_arg(
    ctx: &mut LowerCtx,
    ptr: ValueId,
    fid: crate::ssa::Kernel,
    arg: Operand,
) {
    let nonnull = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ICmp(IPred::Ne, Operand::Value(ptr), Operand::ConstPtrNull),
        Type::Bool,
        None,
    );
    emit_cond_call(ctx, nonnull, fid, arg);
}

/// `if (hdr.flags & flag) fid(hdr)` — the u16 `flags` at +6 read as
/// the high half of the u32 at +4; leaves `cur_block` on the join.
fn emit_cond_call(ctx: &mut LowerCtx, cond: ValueId, fid: crate::ssa::Kernel, arg: Operand) {
    let call_blk = ctx.f.add_block();
    let join_blk = ctx.f.add_block();
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond: Operand::Value(cond),
            then_blk: call_blk,
            else_blk: join_blk,
        },
    );
    ctx.cur_block = call_blk;
    ctx.f
        .append_void(ctx.cur_block, InstKind::call(fid, vec![arg]));
    ctx.f.set_term(ctx.cur_block, Terminator::Br(join_blk));
    ctx.cur_block = join_blk;
}
