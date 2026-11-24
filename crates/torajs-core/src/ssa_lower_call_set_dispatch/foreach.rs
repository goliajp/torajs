//! `<Set>.forEach` lowering — the iterator loop and the two helpers
//! only it calls, moved out of the parent whole at the file-size
//! target.

use crate::ast::{Expr, ExprId};
use crate::ssa::{FuncId, IPred, InstKind, Operand, Terminator, Type, ValueId};
use crate::ssa_lower::LowerCtx;

/// `s.forEach(cb, ...trailing)` per spec §24.2.3.6. Callback shape is
/// `(value, value, set)` — the storage key is the Set element so we
/// re-box it twice (value side is the pinned ANY_UNDEF placeholder).
/// Iterator-loop pattern mirrors Map.forEach: `map_iter_next` advances
/// a sentinel cursor through live entries, loads (k_tag, k_val) into
/// stack slots, double-re-boxes into independent Any pairs (avoids
/// double-drop on a shared box), then calls cb with devirt routing.
pub(super) fn emit_set_for_each(
    ctx: &mut LowerCtx<'_>,
    recv_op: Operand,
    args: &[ExprId],
) -> Operand {
    // S316 — ES §24.2.3.6 silently ignores trailing args past cb.
    debug_assert!(!args.is_empty());
    let known_fid: Option<FuncId> = match ctx.ast.get_expr(args[0]) {
        Expr::Closure { fn_name, .. } => ctx.fn_table.get(fn_name).copied(),
        Expr::Ident(name) if !ctx.locals.contains_key(name) => ctx.fn_table.get(name).copied(),
        _ => None,
    };
    let fn_val = ctx.lower_expr(args[0]);
    let fn_ty = ctx.operand_ty(&fn_val);
    // env and owned thisArg park for the throw path (Map.forEach mirror)
    let env_tok = ctx.park_owned_temp(args[0], &fn_val);
    let hof_this = crate::ssa_lower_call_recv_gate::lower_hof_this(ctx, args, 0, fn_val, fn_ty);
    let this_arg = hof_this.recv;

    // the walk record and its throw-path close are Map.forEach's
    let i_slot = crate::ssa_lower_call_map_foreach::walk_record(ctx, "__set_iter_i");
    let close_tok = crate::ssa_lower_call_map_foreach::park_walk_close(ctx, i_slot);
    let kt_slot = ctx.alloca(Type::I64, Some("__set_iter_kt"));
    let kv_slot = ctx.alloca(Type::I64, Some("__set_iter_kv"));
    let vt_slot = ctx.alloca(Type::I64, Some("__set_iter_vt"));
    let vv_slot = ctx.alloca(Type::I64, Some("__set_iter_vv"));

    let header_blk = ctx.f.add_block();
    let body_blk = ctx.f.add_block();
    let after_blk = ctx.f.add_block();
    ctx.f.set_term(ctx.cur_block, Terminator::Br(header_blk));

    ctx.cur_block = header_blk;
    let live = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(
            ctx.intrinsics.map_iter_next,
            vec![
                recv_op,
                Operand::Value(i_slot),
                Operand::Value(kt_slot),
                Operand::Value(kv_slot),
                Operand::Value(vt_slot),
                Operand::Value(vv_slot),
            ],
        ),
        Type::I64,
        None,
    );
    let cond = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ICmp(IPred::Ne, Operand::Value(live), Operand::ConstI64(0)),
        Type::Bool,
        None,
    );
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond: Operand::Value(cond),
            then_blk: body_blk,
            else_blk: after_blk,
        },
    );

    ctx.cur_block = body_blk;
    let kt_v = load_i64(ctx, kt_slot);
    let kv_v = load_i64(ctx, kv_slot);
    // Re-box twice so each closure arg is an independently-owned Any-box
    // (avoids double-drop on a shared box).
    let v_box1 = box_pair(ctx, kt_v, kv_v);
    let v_box2 = box_pair(ctx, kt_v, kv_v);
    // both boxes carry the one member: one reference covers the visit
    let held = crate::ssa_lower_call_map_foreach::hold_entry(ctx, &[v_box1]);
    // §24.2.3.6 hands the member as BOTH the value and the key, so a
    // declared `number` parameter takes each through the slot kernel
    // (Map.forEach's twin: the generic conversion runs §7.1.4 and
    // spends the F64 sentinel for an ordinary NaN).
    let has_this = this_arg.is_some_and(|r| r.gate.is_none());
    let sig_skip = usize::from(this_arg.is_some());
    let boxed_fn =
        crate::ssa_lower_call_arr_ho_loop::boxed_fn_slot(ctx, known_fid, fn_ty, sig_skip);
    let (a0, a1) = if boxed_fn {
        (Operand::Value(v_box1), Operand::Value(v_box2))
    } else {
        (
            crate::ssa_lower_call_map_foreach::slot_value_for_typed_param(
                ctx, fn_ty, has_this, 0, v_box1,
            ),
            crate::ssa_lower_call_map_foreach::slot_value_for_typed_param(
                ctx, fn_ty, has_this, 1, v_box2,
            ),
        )
    };
    // the call itself is Map.forEach's (argv face, boxed entry, devirt)
    let walk = crate::ssa_lower_call_map_foreach::WalkCall {
        known_fid,
        fn_val,
        fn_ty,
        this_arg,
        boxed_fn,
    };
    crate::ssa_lower_call_map_foreach::emit_walk_call(ctx, args[0], &walk, [a0, a1, recv_op]);
    crate::ssa_lower_call_map_foreach::release_entry(ctx, held);
    ctx.f.set_term(ctx.cur_block, Terminator::Br(header_blk));

    ctx.cur_block = after_blk;
    ctx.pop_throw_temp(close_tok);
    // RFC 20260705 chunk 552 — release an inline arrow's minted env
    // after the loop consumed it.
    ctx.unpark_owned_temp(env_tok);
    ctx.release_owned_temp(args[0], &fn_val);
    hof_this.release(ctx);
    Operand::ConstI64(0)
}

fn load_i64(ctx: &mut LowerCtx<'_>, slot: ValueId) -> ValueId {
    ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::I64, Operand::Value(slot), 0),
        Type::I64,
        None,
    )
}

fn box_pair(ctx: &mut LowerCtx<'_>, tag: ValueId, val: ValueId) -> ValueId {
    ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(
            ctx.intrinsics.any_box,
            vec![Operand::Value(tag), Operand::Value(val)],
        ),
        Type::Any,
        None,
    )
}
