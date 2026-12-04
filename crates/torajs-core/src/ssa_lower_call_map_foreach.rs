//! `<Map>.forEach` lowering — the iterator loop, moved out of
//! [`crate::ssa_lower_call_map_dispatch`] whole (rotation 597) because
//! that file had run out of room under the 500-line cap and this is
//! the one family in it big enough to be worth a sibling.
//!
//! Its parent's module doc used to say `forEach` "stays inline —
//! splitting it to a helper would not reduce LOC and would force
//! threading 4 stack slots through a signature". That argument is
//! about extracting a HELPER within the same file, and it still
//! holds: nothing here is split, the whole family moved together with
//! the two loads-and-boxes helpers only it calls.

use crate::ast::{Expr, ExprId};
use crate::ssa::{FuncId, IPred, InstKind, Operand, Terminator, Type, ValueId};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_call_recv_gate::{HofRecv, call_hof_cb};

/// `m.forEach(cb, ...trailing)` per spec §23.1.3.5. Iterator-loop pattern:
/// `map_iter_next` advances a walk record ([`walk_record`]) through live
/// entries, loads (key_tag, key_val, val_tag, val_val) into stack slots,
/// re-boxes into Any pairs, then calls `cb(value, key, map)`. Devirts to
/// direct call when args[0] is a known Closure/FnDecl.
pub(crate) fn emit_map_for_each(
    ctx: &mut LowerCtx<'_>,
    recv_op: Operand,
    args: &[ExprId],
) -> Operand {
    // S316 — ES §23.1.3.5 silently ignores trailing args past cb. check.rs
    // S270 typecheck-drops them; mirror lower-and-drop here (S272 idiom).
    debug_assert!(!args.is_empty());
    // Lower the callback (Closure or FnSig). Devirt opportunity if args[0]
    // is an Expr::Closure or Ident → known FuncId.
    let known_fid: Option<FuncId> = match ctx.ast.get_expr(args[0]) {
        Expr::Closure { fn_name, .. } => ctx.fn_table.get(fn_name).copied(),
        Expr::Ident(name) if !ctx.locals.contains_key(name) => ctx.fn_table.get(name).copied(),
        _ => None,
    };
    let fn_val = ctx.lower_expr(args[0]);
    let fn_ty = ctx.operand_ty(&fn_val);
    // The minted callback env and an owned thisArg are live for the
    // whole walk; a throwing callback (or a throwing trailing argument)
    // leaves through a throw check without reaching the releases after
    // it, so both park for that path.
    let env_tok = ctx.park_owned_temp(args[0], &fn_val);
    let hof_this = crate::ssa_lower_call_recv_gate::lower_hof_this(ctx, args, 0, fn_val, fn_ty);
    let this_arg = hof_this.recv;

    let i_slot = walk_record(ctx, "__map_iter_i");
    let close_tok = park_walk_close(ctx, i_slot);
    let kt_slot = ctx.alloca(Type::I64, Some("__map_iter_kt"));
    let kv_slot = ctx.alloca(Type::I64, Some("__map_iter_kv"));
    let vt_slot = ctx.alloca(Type::I64, Some("__map_iter_vt"));
    let vv_slot = ctx.alloca(Type::I64, Some("__map_iter_vv"));

    let header_blk = ctx.f.add_block();
    let body_blk = ctx.f.add_block();
    let after_blk = ctx.f.add_block();
    ctx.f.set_term(ctx.cur_block, Terminator::Br(header_blk));

    // header — advance the iterator; exit when no more live entries.
    ctx.cur_block = header_blk;
    let live = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::call(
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

    // body — re-box the (tag, payload) pairs into Any-boxes, then call
    // the closure with (value, key, map) per spec §23.1.3.6.
    ctx.cur_block = body_blk;
    let kt_v = load_i64(ctx, kt_slot);
    let kv_v = load_i64(ctx, kv_slot);
    let vt_v = load_i64(ctx, vt_slot);
    let vv_v = load_i64(ctx, vv_slot);
    let k_box = box_pair(ctx, kt_v, kv_v);
    let v_box = box_pair(ctx, vt_v, vv_v);
    let held = hold_entry(ctx, &[k_box, v_box]);
    // A typed `number` callback parameter takes the value through the
    // slot kernel rather than through the generic Any -> number
    // conversion the call boundary would pick: that one runs §7.1.4,
    // which turns the undefined tag into an ordinary NaN and spends
    // the F64 sentinel the parameter could have carried. `typeof v`
    // then answered "number" where `m.get(k)` on the same entry
    // answered "undefined".
    let sig_skip = usize::from(this_arg.is_some());
    let native_this = this_arg.is_some_and(|r| r.gate.is_none());
    let boxed_fn =
        crate::ssa_lower_call_arr_ho_loop::boxed_fn_slot(ctx, known_fid, fn_ty, sig_skip);
    let v_arg = if boxed_fn {
        Operand::Value(v_box)
    } else {
        slot_value_for_typed_param(ctx, fn_ty, native_this, 0, v_box)
    };
    let walk = WalkCall {
        known_fid,
        fn_val,
        fn_ty,
        this_arg,
        boxed_fn,
    };
    emit_walk_call(ctx, args[0], &walk, [v_arg, Operand::Value(k_box), recv_op]);
    release_entry(ctx, held);
    ctx.f.set_term(ctx.cur_block, Terminator::Br(header_blk));

    ctx.cur_block = after_blk;
    // the call that ran out already took the record off the chain
    ctx.pop_throw_temp(close_tok);
    // RFC 20260705 chunk 552 — release an inline arrow's minted env
    // after the loop consumed it.
    ctx.unpark_owned_temp(env_tok);
    ctx.release_owned_temp(args[0], &fn_val);
    hof_this.release(ctx);
    Operand::ConstI64(0)
}

/// The callback of one Map / Set walk and how each visit calls it.
pub(crate) struct WalkCall {
    pub(crate) known_fid: Option<FuncId>,
    pub(crate) fn_val: Operand,
    pub(crate) fn_ty: Type,
    pub(crate) this_arg: Option<HofRecv>,
    /// A fn-typed parameter meets a box (`boxed_fn_slot`).
    pub(crate) boxed_fn: bool,
}

/// One visit's call of a Map / Set walk's callback `cb` with `spec`, the
/// (value, key, receiver) list, followed by its throw check.
///
/// §24.1.3.5 step 5.d / §24.2.3.6 step 8.a.iii ReturnIfAbrupt: a throwing
/// callback ends the walk. The check comes before the discarded result is
/// released: a callback that threw returned a sentinel the caller does not
/// own, so only the normal path releases it.
pub(crate) fn emit_walk_call(ctx: &mut LowerCtx<'_>, cb: ExprId, w: &WalkCall, spec: [Operand; 3]) {
    let sig_skip = usize::from(w.this_arg.is_some());
    let mut cb_args = spec.to_vec();
    if let Some(t) = &w.this_arg {
        cb_args.insert(0, t.op);
    }
    // Rotation 363 — an argv-face callback (collector's HOF-anon
    // arm admits `forEach` on ANY receiver spelling, these channels
    // included) must not take the direct / devirt call: its
    // reshaped sig leads with the synthetic argv pointer, and the
    // positional (value, key, map) would land in it (probe x1:
    // silent no-op loop). Route through the boxed variadic pack —
    // borrows only, the adapter's materialize incs what it stores,
    // so the direct lane's per-iteration transfer inc is skipped.
    if crate::ast::argv_face_callback::lane_takes_argv_face(ctx.ast, cb)
        || crate::ssa_lower_call_arr_ho::cb_face::census_callback(ctx, cb, w.fn_ty)
    {
        let r = crate::ssa_lower_call_arr_ho_loop::emit_argv_face_call(
            ctx, &w.fn_val, w.fn_ty, cb_args, sig_skip, 3,
        );
        ctx.check_kernel_for(w.known_fid);
        crate::ssa_lower_call_arr_ho_loop::release_discarded(ctx, r);
        return;
    }
    // The receiver is passed as the 3rd callback arg per spec — a
    // borrow, like the array HOF lanes pass `O` (`cb_args`): a
    // callback parameter takes no stake, and a body that keeps the
    // value incs on its own store. Rotation 552 — the per-iteration
    // "transfer" inc that stood here had no matching release
    // anywhere, so every walk that reached its callback once leaked
    // the whole receiver (387MB / 600k single-entry maps, throw or no
    // throw).
    let (fn_val, fn_ty) = (w.fn_val, w.fn_ty);
    // a fn-typed parameter meets a box: the boxed entry hands the call
    // to the all-`any` twin
    let r = match w.known_fid {
        _ if w.boxed_fn => {
            let r = crate::ssa_lower_call_arr_ho_loop::emit_argv_face_call(
                ctx, &fn_val, fn_ty, cb_args, sig_skip, 3,
            );
            ctx.check_kernel_for(w.known_fid);
            r
        }
        Some(fid) => {
            let (r, group) = ctx.call_fn_value_devirt(fid, fn_val, fn_ty, cb_args, sig_skip, 3);
            ctx.check_pending(group, None);
            r
        }
        None => {
            let (r, group) = call_hof_cb(ctx, fn_val, fn_ty, cb_args, w.this_arg.as_ref(), 3);
            ctx.check_always(group, None);
            r
        }
    };
    crate::ssa_lower_call_arr_ho_loop::release_discarded(ctx, r);
}

/// One visit's own references on the entry it hands the callback.
pub(crate) struct HeldEntry {
    boxes: Vec<(ValueId, usize)>,
}

/// Take a reference on each of `boxes` (the visited key and value,
/// which `map_iter_next` lends straight out of the entry) for the
/// length of the callback: the callback can delete the entry or clear
/// the Map, which releases the entry's own references while its
/// parameters still read them (§24.1.3.5 calls the callback with the
/// values, not with places in the Map). Parked for the throw path.
pub(crate) fn hold_entry(ctx: &mut LowerCtx<'_>, boxes: &[ValueId]) -> HeldEntry {
    let boxes = boxes
        .iter()
        .map(|&b| {
            ctx.emit_any_rc_inc_in(ctx.cur_block, Operand::Value(b));
            (b, ctx.push_throw_temp(Operand::Value(b), Type::Any))
        })
        .collect();
    HeldEntry { boxes }
}

/// Release what [`hold_entry`] took, on the normal path after the call.
pub(crate) fn release_entry(ctx: &mut LowerCtx<'_>, held: HeldEntry) {
    for (b, tok) in held.boxes.into_iter().rev() {
        ctx.pop_throw_temp(tok);
        ctx.emit_any_rc_dec(Operand::Value(b));
    }
}

/// The runtime kernel that takes a walk record off its Map's cursor
/// chain; declared for programs that spell `forEach`.
pub(crate) const CURSOR_CLOSE: &str = "__torajs_map_cursor_close";

/// Byte size of the runtime's walk record (`MapCursor`: map, position,
/// chain link).
const WALK_RECORD_BYTES: u64 = 24;

/// A fresh walk record for `map_iter_next`, in the not-yet-registered
/// state (`map = NULL`, `pos = -1`): the first call registers it on the
/// Map, whose compaction and `clear` then keep its position right, and
/// the call that runs out unregisters it.
pub(crate) fn walk_record(ctx: &mut LowerCtx<'_>, name: &str) -> ValueId {
    let rec = ctx.f.append_inst(
        crate::ssa::BlockId(0),
        InstKind::AllocaBytes(WALK_RECORD_BYTES),
        Type::Ptr,
        Some(name),
    );
    for (v, off) in [(Operand::ConstI64(0), 0), (Operand::ConstI64(-1), 8)] {
        ctx.f
            .append_void(ctx.cur_block, InstKind::Store(v, Operand::Value(rec), off));
    }
    rec
}

/// Park the close of walk record `rec` for the throw path — a callback
/// that throws leaves the walk before the call that would have run out.
/// Parked after the receiver's hold, so the throw path closes the
/// record before it releases the Map.
pub(crate) fn park_walk_close(ctx: &mut LowerCtx<'_>, rec: ValueId) -> usize {
    let close = ctx
        .fn_table
        .kernel(CURSOR_CLOSE)
        .expect("a program that walks a Map with forEach declares the cursor close");
    ctx.push_throw_close(close, rec)
}

/// Declare [`CURSOR_CLOSE`], which the intrinsic table does not carry.
pub(crate) fn declare_cursor_close(
    module: &mut crate::ssa::Module,
    fn_table: &mut crate::ssa::FnTable,
) {
    crate::ssa_lower_synthesize_main::declare_intrinsic(
        module,
        fn_table,
        CURSOR_CLOSE,
        &[Type::Ptr],
        Type::Void,
    );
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
        InstKind::call(
            ctx.intrinsics.any_box,
            vec![Operand::Value(tag), Operand::Value(val)],
        ),
        Type::Any,
        None,
    )
}

/// The value operand a callback's user parameter `idx` takes it at.
///
/// An Any box everywhere except a declared `number` parameter, which
/// takes the F64 slot kernel — see the call site for why the generic
/// conversion is the wrong one there. Answering the box unchanged is
/// what every other parameter shape wants, so the check is one
/// signature lookup on a cold path. Shared with the Set lane, whose
/// callback takes the member twice.
pub(crate) fn slot_value_for_typed_param(
    ctx: &mut LowerCtx<'_>,
    fn_ty: Type,
    has_this: bool,
    idx: usize,
    v_box: ValueId,
) -> Operand {
    let boxed = Operand::Value(v_box);
    let skip = usize::from(has_this) + idx;
    let Some(tys) = ctx.sig_param_tys(fn_ty) else {
        return boxed;
    };
    if tys.get(skip) != Some(&Type::F64) {
        return boxed;
    }
    Operand::Value(ctx.f.append_inst(
        ctx.cur_block,
        InstKind::call(ctx.intrinsics.any_to_f64_slot, vec![boxed]),
        Type::F64,
        None,
    ))
}
