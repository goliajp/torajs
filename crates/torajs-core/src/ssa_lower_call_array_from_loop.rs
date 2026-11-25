//! `Array.from(iter, mapFn)` map-loop emission split out of
//! [`crate::ssa_lower_call_array_from`] (rotation 260 file-size
//! split — the thisArg thread pushed the parent to 499). Bodies
//! verbatim; the parent keeps dispatch + src materialization.

use crate::ast::{Expr, ExprId};
use crate::ssa::{
    BinOp as SsaBinOp, BlockId, FuncId, IPred, InstKind, Operand, Terminator, Type, ValueId,
};
use crate::ssa_lower::{ARR_LEN_OFF, LowerCtx, PreReserveState, intern_arr_layout};
use crate::ssa_lower_call_arr_ho::cb_face::from_face;

/// S151 — `Array.from(iter, mapFn)` per ES §23.1.2.1. mapFn shape:
/// `(elem) → R` or `(elem, idx) → R`. Strategy: walk `src_arr_op`, per-elem
/// call mapFn, push into a pre-sized `Array<R>`. The intermediate src is
/// dropped post-loop (we own it).
/// Pre-size dst to src.length (each iteration pushes exactly one
/// element, so capacity is exact) and answer `(src_len, dst_slot)` with
/// the reservation's inline-append state. dst is a temporary no user
/// code can name until the call answers it, so its length word waits
/// in a register until the exit (`PreReserveState::defer_len`).
/// Chunk 625 precedent (flat_map) — an Any dst allocates the
/// FLAG_ARR_ANY flavor: push_unchecked's 8B store is layout-correct
/// (any slots ARE box bits), but the block must self-describe as Any
/// for the kind-aware readers. B1 — reserve never moves the cell;
/// the write-back is retired.
fn alloc_from_dst(
    ctx: &mut LowerCtx<'_>,
    src_arr_val: crate::ssa::ValueId,
    dst_elem_ty: Type,
    dst_arr_ty: Type,
) -> (crate::ssa::ValueId, crate::ssa::ValueId, PreReserveState) {
    let src_len = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::I64, Operand::Value(src_arr_val), ARR_LEN_OFF),
        Type::I64,
        None,
    );
    let dst_alloc_fn = if dst_elem_ty == Type::Any {
        ctx.intrinsics.arr_alloc_any
    } else {
        ctx.intrinsics.arr_alloc
    };
    let dst_arr = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(dst_alloc_fn, vec![Operand::Value(src_len)]),
        dst_arr_ty,
        None,
    );
    let dst_slot = ctx.alloca(dst_arr_ty, Some("__from_dst"));
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(Operand::Value(dst_arr), Operand::Value(dst_slot), 0),
    );
    let cur_dst0 = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(dst_arr_ty, Operand::Value(dst_slot), 0),
        dst_arr_ty,
        None,
    );
    let reserved = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(
            ctx.intrinsics.arr_reserve,
            vec![Operand::Value(cur_dst0), Operand::Value(src_len)],
        ),
        dst_arr_ty,
        None,
    );
    let fast = ctx.emit_prereserved_state(reserved, true);
    (src_len, dst_slot, fast)
}

pub(crate) fn emit_map_loop(
    ctx: &mut LowerCtx<'_>,
    src_arr_op: Operand,
    args: &[ExprId],
    eid: ExprId,
    live: Option<Operand>,
) -> Operand {
    let src_arr_val = match src_arr_op {
        Operand::Value(v) => v,
        _ => unreachable!("Type::Arr is always SSA Value"),
    };
    let src_arr_ty = ctx.operand_ty(&Operand::Value(src_arr_val));
    let src_elem_ty = match src_arr_ty {
        Type::Arr(id) => ctx.arr_layouts[id.0 as usize],
        _ => unreachable!(),
    };
    let fn_val = ctx.lower_expr(args[1]);
    // A throwing mapFn (or a throwing argument after it) leaves through
    // a throw check; what this lowering owns until the exit is parked so
    // that edge releases it.
    let src_tok = ctx.push_throw_temp(Operand::Value(src_arr_val), src_arr_ty);
    let live_tok = live.map(|l| {
        let ty = ctx.operand_ty(&l);
        (l, ty, ctx.push_throw_temp(l, ty))
    });
    let fn_tok = ctx.park_owned_temp(args[1], &fn_val);
    // Rotation 364 — an argv-face mapFn (one reading `arguments`
    // values, or typed slots fed `any` elements: `cb_face`) takes the
    // boxed variadic dispatch (`emit_argv_face_call`) with the full
    // §23.1.2.1 «kValue, k» pair, never the direct / devirt call. The
    // ret of the face drives the dst layout; the conv unboxes to it.
    let fn_ty = ctx.operand_ty(&fn_val);
    let (fn_ty, argv_face) = from_face(ctx, args, fn_ty, src_arr_ty, eid);
    let known_fid: Option<FuncId> = if argv_face {
        None
    } else {
        match ctx.ast.get_expr(args[1]) {
            Expr::Closure { fn_name, .. } => ctx.fn_table.get(fn_name).copied(),
            Expr::Ident(name) if !ctx.locals.contains_key(name) => ctx.fn_table.get(name).copied(),
            _ => None,
        }
    };
    let hof_this = crate::ssa_lower_call_recv_gate::lower_hof_this(ctx, args, 1, fn_val, fn_ty);
    let this_arg = hof_this.recv;
    let (sig_params, dst_elem_ty) = match fn_ty {
        Type::FnSig(s) | Type::Closure(s) => {
            let (p, r) = ctx.fn_sigs[s.0 as usize].clone();
            (p, r)
        }
        _ => {
            panic!("ssa-lower: Array.from(iter, mapFn): 2nd arg must be a function, got {fn_ty:?}")
        }
    };
    let dst_arr_id = intern_arr_layout(ctx.arr_layouts, dst_elem_ty);
    let dst_arr_ty = Type::Arr(dst_arr_id);
    let (src_len, dst_slot, fast) = alloc_from_dst(ctx, src_arr_val, dst_elem_ty, dst_arr_ty);
    let header_blk = ctx.f.add_block();
    let body_blk = ctx.f.add_block();
    let after_blk = ctx.f.add_block();
    let i_slot = ctx.alloca(Type::I64, Some("__from_i"));
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(Operand::ConstI64(0), Operand::Value(i_slot), 0),
    );
    ctx.f.set_term(ctx.cur_block, Terminator::Br(header_blk));
    emit_header(ctx, header_blk, i_slot, src_len, live, body_blk, after_blk);
    // body — elem = src[i]; mapped = mapFn(elem [, i]); dst.push(mapped); i++
    // A throwing mapFn releases dst through the slot, its length
    // settled from the running count first.
    ctx.cur_block = body_blk;
    let dst_tok = ctx.push_throw_arr_slot(dst_slot, dst_arr_ty, Some(fast.len_slot));
    let i_body = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::I64, Operand::Value(i_slot), 0),
        Type::I64,
        None,
    );
    let (off_base, off) = ctx.emit_arr_slot_byte_offset(
        Operand::Value(src_arr_val),
        Operand::Value(i_body),
        8,
        false,
    );
    let elem = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::LoadDyn(src_elem_ty, off_base, off),
        src_elem_ty,
        None,
    );
    let elem = if src_elem_ty == Type::Any {
        ctx.emit_any_slot_hole_as_undefined(elem)
    } else {
        elem
    };
    // Borrowed-read: refcounted elem types need rc_inc so mapFn's
    // parameter ownership balances against the src walker keeping its
    // slot.
    if src_elem_ty.is_refcounted() {
        ctx.emit_rc_inc(Operand::Value(elem));
    }
    // mapFn argv: [elem] or [elem, i] per sig arity. The i64 → f64
    // alignment that used to follow is one direction of the shared
    // argument contract, which the call lanes below now apply for
    // every parameter — spelling it here too would only repeat it.
    let mut call_args: Vec<Operand> = Vec::with_capacity(3);
    if let Some(t) = &this_arg {
        call_args.push(t.op);
    }
    call_args.push(Operand::Value(elem));
    // An argv-face mapFn takes the FULL spec pair — its sig's params
    // are the synthetic argv head, not positional slots.
    if argv_face || sig_params.len() >= 2 {
        call_args.push(Operand::Value(i_body));
    }
    let sig_skip = usize::from(this_arg.is_some());
    let mapped = if argv_face {
        crate::ssa_lower_call_arr_ho_loop::emit_argv_face_call(
            ctx, &fn_val, fn_ty, call_args, sig_skip, 2,
        )
    } else {
        let r = match known_fid {
            Some(fid) => ctx.call_fn_value_devirt(fid, fn_val, fn_ty, call_args, sig_skip, 2),
            None => crate::ssa_lower_call_recv_gate::call_hof_cb(
                ctx,
                fn_val,
                fn_ty,
                call_args,
                this_arg.as_ref(),
                2,
            ),
        };
        // §23.1.2.1 IfAbruptCloseIterator — a throwing
        // mapFn ends the walk (the argv-face conv checks on its own).
        ctx.emit_throw_check(known_fid);
        r
    };
    let _ = ctx.emit_prereserved_push(fast, Operand::Value(mapped));
    ctx.unpark_owned_temp(dst_tok);
    let i_then = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::I64, Operand::Value(i_slot), 0),
        Type::I64,
        None,
    );
    let i_next = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::BinOp(SsaBinOp::Add, Operand::Value(i_then), Operand::ConstI64(1)),
        Type::I64,
        None,
    );
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(Operand::Value(i_next), Operand::Value(i_slot), 0),
    );
    ctx.f.set_term(ctx.cur_block, Terminator::Br(header_blk));
    // after — drop the intermediate src array we owned, then return dst.
    // mapFn ownership of refcounted arg was rc_inc'd above so src elements
    // stay live until src drop here.
    ctx.cur_block = after_blk;
    ctx.emit_prereserved_len_writeback(fast);
    ctx.unpark_owned_temp(fn_tok);
    if let Some((l, ty, tok)) = live_tok {
        ctx.pop_throw_temp(tok);
        ctx.emit_drop_value(l, ty);
    }
    ctx.pop_throw_temp(src_tok);
    ctx.emit_drop_value(Operand::Value(src_arr_val), src_arr_ty);
    // RFC 20260705 chunk 552 — release an inline arrow's minted env
    // after the loop consumed it.
    ctx.release_owned_temp(args[1], &fn_val);
    hof_this.release(ctx);
    let final_dst = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(dst_arr_ty, Operand::Value(dst_slot), 0),
        dst_arr_ty,
        None,
    );
    Operand::Value(final_dst)
}

/// The loop header: `i < src.length` against the length read before the
/// walk, into the body or out to `after_blk`; with a `live` source, also
/// `i < live.length` as it is now.
fn emit_header(
    ctx: &mut LowerCtx<'_>,
    header_blk: BlockId,
    i_slot: ValueId,
    src_len: ValueId,
    live: Option<Operand>,
    body_blk: BlockId,
    after_blk: BlockId,
) {
    ctx.cur_block = header_blk;
    let i_now = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::I64, Operand::Value(i_slot), 0),
        Type::I64,
        None,
    );
    let cmp = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ICmp(IPred::Slt, Operand::Value(i_now), Operand::Value(src_len)),
        Type::Bool,
        None,
    );
    let in_copy = match live {
        Some(l) => {
            let blk = ctx.f.add_block();
            let live_len = ctx.f.append_inst(
                blk,
                InstKind::Load(Type::I64, l, ARR_LEN_OFF),
                Type::I64,
                None,
            );
            let in_live = ctx.f.append_inst(
                blk,
                InstKind::ICmp(IPred::Slt, Operand::Value(i_now), Operand::Value(live_len)),
                Type::Bool,
                None,
            );
            ctx.f.set_term(
                blk,
                Terminator::CondBr {
                    cond: Operand::Value(in_live),
                    then_blk: body_blk,
                    else_blk: after_blk,
                },
            );
            blk
        }
        None => body_blk,
    };
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond: Operand::Value(cmp),
            then_blk: in_copy,
            else_blk: after_blk,
        },
    );
}
