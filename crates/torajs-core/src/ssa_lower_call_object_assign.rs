//! `Object.assign(target, ...sources)` namespace static method pulled
//! out of [`crate::ssa_lower::lower_expr_inner`] `Expr::Call` dispatch
//! as chunk-20 of the `Expr::Call` god-arm decomp.
//!
//! S127-3 — N sources per ES §20.1.2.1. Copy each source's own
//! enumerable properties into the target, left-to-right; last-source-
//! wins emerges naturally from the per-write drop-old dance.
//!
//! RFC 20260714-objlit-accessor blade 8 — the copy walks PROPERTIES,
//! not layout slots. §20.1.2.1 step 4.c.ii reads each source key with
//! [[Get]] and writes the target with [[Set]], so an accessor on either
//! side is reached through its own half:
//!
//! * a source getter contributes what it ANSWERS (pre-fix the whole
//!   shape was rejected — the source's `__getter_v` slot made its
//!   struct type differ from the target's plain `v`);
//! * a target setter RECEIVES the value (a plain slot copy would have
//!   overwritten the setter closure);
//! * a target get-only property throws `TypeError` (ES §10.1.9) — tr
//!   used to copy the SOURCE's getter closure over it and answer the
//!   source's value, silently.
//!
//! Ownership per write, delegated to `ssa_lower_struct_own_props`:
//! a data slot takes the value's reference (a borrowed field load is
//! retained first, an owned getter result stored as-is); a setter is a
//! call, so an owned value is released after it returns.
//!
//! §20.1.2.1 is a SHALLOW copy — `Get` hands over the source's own
//! reference. tr used to deep-clone an `Arr` field (`arr_slice` +
//! per-element rc_inc), so `Object.assign(t, s); s.arr.push(x)` left
//! `t.arr` short one element where bun shares the array.
//!
//! Returns `Some(target_op)` (target passed through for chaining, per
//! spec). `None` lets the caller fall through when the callee isn't
//! `Object.assign` or `args.is_empty()`.

use crate::ast::{Expr, ExprId};
use crate::ssa::{IPred, InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_struct_own_props::{
    PropSink, emit_prop_store, emit_prop_store_any, emit_prop_value, own_prop_sinks, own_props,
};

pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    callee: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    let (ns_id, m_name) = match ctx.ast.get_expr(callee) {
        Expr::Member { obj, name } => (*obj, name.clone()),
        _ => return None,
    };
    if m_name != "assign" {
        return None;
    }
    let Expr::Ident(ns) = ctx.ast.get_expr(ns_id) else {
        return None;
    };
    if ns != "Object" {
        return None;
    }
    if args.is_empty() {
        return None;
    }
    let mut target_op = ctx.lower_expr(args[0]);
    let mut target_ty = ctx.operand_ty(&target_op);
    // `o as any` lowers to the cell itself, but the program asked for
    // the any lane: §20.1.2.1 [[Set]]s each source key, and a value
    // the layout slot cannot spell, or a key the layout lacks, goes
    // where the runtime's [[Set]] puts it
    if matches!(target_ty, Type::Obj(_))
        && matches!(ctx.ast.get_expr(args[0]), Expr::As { ty_ann, .. } if ty_ann == "any")
    {
        target_op = ctx.box_to_any(target_op);
        target_ty = Type::Any;
    }
    // `any` target — the checker green-lit the runtime §20.1.2.1
    // walk; one anyv_assign call per source keeps last-source-wins
    // in write order. Sources box to any (borrow shapes take +1 via
    // the transfer predicate; owned temps hand their ref to the box)
    // and release after the kernel returns — it only borrows them.
    //
    // Empty-struct target (`Object.assign({}, ...)` idiom) — the
    // struct has no slot for any prop, so the anyv_assign kernel
    // would loud-reject every write on the boxed struct receiver.
    // Alloc a fresh dynobj as the real target instead; drop the
    // just-lowered empty-struct temp. The fresh dynobj is refcnt=1
    // (owned), so the result skips the owned_result_inc that the
    // borrow-shaped `any` target arm needs.
    let empty_struct_target = matches!(
        &target_ty,
        Type::Obj(sid) if ctx.struct_layouts[sid.0 as usize].is_empty()
    );
    // A primitive target takes the same route: ToObject wraps it and the
    // wrapper is the answer. It is not `Any`, so it has to be boxed on
    // the way into the kernel below -- which is exactly what that arm's
    // comment has always described.
    let primitive_target = matches!(
        target_ty,
        Type::I64 | Type::I32 | Type::F64 | Type::Bool | Type::Str | Type::Symbol
    );
    if matches!(target_ty, Type::Any) || empty_struct_target || primitive_target {
        let (walk_target, target_is_fresh) = if empty_struct_target {
            ctx.emit_drop_value(target_op, target_ty);
            let dynobj = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::Call(ctx.intrinsics.dynobj_alloc, vec![]),
                Type::Ptr,
                None,
            );
            (ctx.box_to_any(Operand::Value(dynobj)), true)
        } else {
            // §20.1.2.1 step 1 is ToObject(target), and for a
            // primitive that means the writes land on a WRAPPER and
            // the wrapper is what the call answers —
            // `typeof Object.assign(1, {})` is "object". Handing the
            // primitive straight to the walk answered the primitive
            // back, which is a wrong value rather than a missing
            // feature, and `gate` cannot see it: no fixture here had
            // a primitive target.
            //
            // The kernel throws on nullish, which the walk below also
            // did — asking it HERE is what §20.1.2.1 orders, and it
            // keeps the answer owned (a fresh wrapper, or +1 on a
            // heap cell), so the result needs no second inc.
            let boxed = if matches!(target_ty, Type::Any) {
                target_op
            } else {
                ctx.box_to_any(target_op)
            };
            let to = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::Call(ctx.intrinsics.anyv_to_object_strict, vec![boxed]),
                Type::Any,
                None,
            );
            ctx.emit_throw_check_releasing(args[0], &target_op);
            (Operand::Value(to), true)
        };
        assign_any_sources(ctx, &args[1..], &walk_target, target_is_fresh);
        if !target_is_fresh {
            ctx.emit_owned_result_inc(walk_target, Type::Any);
        }
        return Some(walk_target);
    }
    // A RegExp target: the walk writes through a view of the cell and
    // the call answers the cell. An owned temp target hands its
    // reference to the answer (released through the view if a source
    // throws); a borrowed one takes a +1.
    if matches!(target_ty, Type::RegExp) {
        let owned = ctx.owned_temp_ty(args[0], &target_op).is_some();
        let view = ctx.box_to_any(target_op);
        assign_any_sources(ctx, &args[1..], &view, owned);
        if !owned {
            ctx.emit_owned_result_inc(target_op, target_ty);
        }
        return Some(target_op);
    }
    let Type::Obj(t_sid) = target_ty else {
        panic!("ssa-lower: Object.assign target must be a struct, got {target_ty:?}");
    };
    // RFC 20260705 owned-result invariant: ES answers the target;
    // the pass-through result carries its own ref (dedicated path,
    // bypasses integrity's lower_noop). An owned temp target hands its
    // reference to the answer, and is released if a source throws.
    let owned = ctx.owned_temp_ty(args[0], &target_op).is_some();
    let parked = owned.then(|| ctx.push_throw_temp(target_op, target_ty));
    assign_struct_sources(ctx, &args[1..], target_op, t_sid);
    match parked {
        Some(t) => ctx.pop_throw_temp(t),
        None => ctx.emit_owned_result_inc(target_op, target_ty),
    }
    Some(target_op)
}

/// Each source onto a struct target, property by property: a source
/// getter answers its value, a target setter receives it.
fn assign_struct_sources(
    ctx: &mut LowerCtx<'_>,
    sources: &[ExprId],
    target_op: Operand,
    t_sid: crate::ssa::StructId,
) {
    let t_layout = ctx.struct_layouts[t_sid.0 as usize].clone();
    let sinks = own_prop_sinks(&t_layout);
    for src_eid in sources {
        let source_op = ctx.lower_expr(*src_eid);
        let src_ty = ctx.operand_ty(&source_op);
        if src_ty == Type::Any {
            any_source_onto_struct(ctx, *src_eid, source_op, target_op);
            continue;
        }
        let Type::Obj(s_sid) = src_ty else {
            panic!("ssa-lower: Object.assign source must be a struct, got {src_ty:?}");
        };
        let s_layout = ctx.struct_layouts[s_sid.0 as usize].clone();
        // §20.1.2.1 step 4.c copies the source's ENUMERABLE own keys,
        // and a `defineProperty` on the source moves that set at run
        // time — which the compile-time member list cannot carry. The
        // header test costs one not-taken branch per source; only past
        // it is each member asked whether it is hidden right now.
        let exotic = crate::ssa_lower_struct_exotic_gate::emit_exotic_field_test(ctx, &source_op);
        for prop in own_props(&s_layout, ctx.fn_sigs) {
            // The checker matched the two property sets key-for-key, so
            // a missing sink here is a compiler bug, not a user error.
            let sink = sinks
                .iter()
                .find(|s| s.key == prop.key)
                .unwrap_or_else(|| {
                    panic!(
                        "ssa-lower: Object.assign source property `{}` has no target sink",
                        prop.key.lossy()
                    )
                })
                .sink;
            let copy_blk = ctx.f.add_block();
            let next_blk = ctx.f.add_block();
            let probe_blk = ctx.f.add_block();
            ctx.f.set_term(
                ctx.cur_block,
                Terminator::CondBr {
                    cond: exotic,
                    then_blk: probe_blk,
                    else_blk: copy_blk,
                },
            );
            // Redefined somewhere on this source — is it THIS member?
            ctx.cur_block = probe_blk;
            let key = ctx.intern_string_literal(&prop.key);
            let hidden = ctx.f.append_inst(
                probe_blk,
                InstKind::Call(
                    ctx.intrinsics.obj_key_is_nonenumerable,
                    vec![source_op, Operand::Value(key)],
                ),
                Type::I64,
                None,
            );
            let keep = ctx.f.append_inst(
                probe_blk,
                InstKind::ICmp(IPred::Eq, Operand::Value(hidden), Operand::ConstI64(0)),
                Type::Bool,
                None,
            );
            ctx.f.set_term(
                probe_blk,
                Terminator::CondBr {
                    cond: Operand::Value(keep),
                    then_blk: copy_blk,
                    else_blk: next_blk,
                },
            );
            ctx.cur_block = copy_blk;
            let (value, val_ty, owned) = emit_prop_value(ctx, &source_op, Some(*src_eid), &prop);
            match sink {
                PropSink::Data { ty, .. } if val_ty == Type::Any && ty != Type::Any => {
                    emit_prop_store_any(ctx, &target_op, &prop.key, value, owned)
                }
                _ => emit_prop_store(ctx, &target_op, &sink, value, owned, val_ty),
            }
            let end = ctx.cur_block;
            ctx.f.set_term(end, Terminator::Br(next_blk));
            ctx.cur_block = next_blk;
        }
        // every member was copied with its own +1, so a fresh source
        // (`Object.assign(t, { a: 1 })`) is released here
        ctx.release_owned_temp(*src_eid, &source_op);
    }
}

/// One `anyv_assign` call per source onto the any-lane walk target. A
/// fresh target is a temp nobody else holds until it is the answer:
/// parked so a source's raise releases it.
fn assign_any_sources(
    ctx: &mut LowerCtx<'_>,
    sources: &[ExprId],
    walk_target: &Operand,
    target_is_fresh: bool,
) {
    let parked = target_is_fresh.then(|| ctx.push_throw_temp(*walk_target, Type::Any));
    for src_eid in sources {
        let s_raw = ctx.lower_expr(*src_eid);
        assign_any_source(ctx, *src_eid, s_raw, walk_target);
    }
    if let Some(t) = parked {
        ctx.pop_throw_temp(t);
    }
}

/// An `any` source onto a struct target: its keys are known only at run
/// time, so the walk [[Set]]s each onto a view of the target, which
/// keeps a value a slot cannot hold in that slot's sidecar.
fn any_source_onto_struct(
    ctx: &mut LowerCtx<'_>,
    src_eid: ExprId,
    source: Operand,
    target: Operand,
) {
    let view = ctx.box_to_any(target);
    assign_any_source(ctx, src_eid, source, &view);
}

/// One `anyv_assign` call copying the lowered source `s_raw` (of
/// expression `src_eid`) onto `walk_target`; the source is released
/// once the kernel, which only borrows it, returns.
fn assign_any_source(
    ctx: &mut LowerCtx<'_>,
    src_eid: ExprId,
    s_raw: Operand,
    walk_target: &Operand,
) {
    let s_ty = ctx.operand_ty(&s_raw);
    let (s_op, we_boxed) = if matches!(s_ty, Type::Any) {
        (s_raw, false)
    } else {
        if !ctx.expr_transfers_ownership(src_eid) && s_ty.is_refcounted() {
            ctx.emit_rc_inc(s_raw);
        }
        (ctx.box_to_any(s_raw), true)
    };
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Call(ctx.intrinsics.anyv_assign, vec![*walk_target, s_op]),
    );
    if we_boxed {
        ctx.emit_drop_value(s_op, Type::Any);
    } else {
        ctx.release_owned_temp(src_eid, &s_op);
    }
    ctx.emit_throw_check(None);
}
