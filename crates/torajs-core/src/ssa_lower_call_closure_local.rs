//! Closure-typed local indirect-call dispatch pulled out of
//! [`crate::ssa_lower::lower_expr_inner`] `Expr::Call` as chunk-16 of the
//! `Expr::Call` god-arm decomp (chunks 1-15 = Arr higher-order +
//! Map dispatch + Set dispatch + Arr.push + Number instance methods +
//! bare-name globals + Str regex methods + Number namespace + Array.from +
//! Arr predicate iter + Arr.flatMap + Object.entries + fn-indirect +
//! Number/String/Boolean coercion + universal methods).
//!
//! M2 closure-local arm — `let f = makeClosure(); f(args);` where the
//! local's recorded type is `Type::Closure(user_sig_id)`. Load env_ptr
//! from the slot (it IS the env), load fn_ptr from `CLOSURE_FN_ADDR_OFF`,
//! intern an env-first sig (Ptr prepended to user-facing params), prepend
//! env_ptr to argv, emit `CallIndirect`. Type::Any target params box
//! concrete args (P0.5 — closure-lift desugar defaults unannotated
//! closure params to Type::Any). Args SHARE (chunk 569): the callee
//! body never drops its params (+0 borrow, same body contract as
//! direct calls), so the historical caller-side rc_inc had no
//! collector and leaked one ref per call; owned-shape temps release
//! after the call instead (call_terminal mirror).
//!
//! Returns `Some(result)` when callee resolves to a `Type::Closure`-typed
//! local; `None` falls through to the caller's
//! [`crate::ssa_lower_call_fn_indirect`] dispatch / `resolve_callee` path.
//! The companion `ssa_lower_call_fn_indirect` handles `Type::FnSig`-typed
//! locals + generalized Call/Closure callees; this sibling handles only
//! the bare-ident Closure local arm because the caller's ordering put it
//! ahead of the fn_indirect dispatch.

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::{CLOSURE_FN_ADDR_OFF, LowerCtx, intern_fn_sig};

mod bindings;
mod retarget;
mod slot_ret;
pub(crate) use bindings::{any_into_obj_slot, boxed_entry_binding};
use bindings::{
    global_argv_face_binding, global_fnsig_mismatch_binding, global_variadic_value_binding,
    recv_gate_reachable,
};
pub(crate) use slot_ret::{emit_face_slot_call, settle as settle_slot_ret};

pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    callee: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    if let Some(op) = retarget::try_lower(ctx, eid, callee, args) {
        return Some(op);
    }
    try_lower_with_this(ctx, eid, callee, args, None)
}

/// Rotation 261 — the `.call`/`.apply` face entry: `this_arg` is the
/// EXPLICIT thisArg expression (§20.2.3.3 / §20.2.3.1), boxed into
/// the promoted `__this` argv slot ahead of the user args. The plain
/// entry above passes `None` and a promoted binding's direct call
/// seeds `undefined` exactly as before.
pub(crate) fn try_lower_with_this(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    callee: ExprId,
    args: &[ExprId],
    this_arg: Option<ExprId>,
) -> Option<Operand> {
    let Expr::Ident(callee_name) = ctx.ast.get_expr(callee) else {
        return None;
    };
    let info = resolve_closure_binding(ctx, callee_name)?;
    let Type::Closure(user_sig_id) = info.ty else {
        return None;
    };

    // RFC 20260708-variadic — a `(...args: E[]) => R`-typed binding never static-dispatches:
    // one binding serves closures of any declared arity (with or without the real-argc slot),
    // so the call boxes its args and routes through the boxed dual entry — which has no
    // `__this` slot, so an explicit-this replay stays loud instead of dropping the receiver.
    if ctx.variadic_locals.contains(callee_name)
        || global_argv_face_binding(ctx, callee_name)
        || global_variadic_value_binding(ctx, callee_name)
        || global_fnsig_mismatch_binding(ctx, callee_name)
        || any_into_obj_slot(ctx, args, user_sig_id)
        || slot_ret::reads_void_face(ctx, eid, user_sig_id)
    {
        if this_arg.is_some() {
            return None;
        }
        let ret_ty = slot_ret::ret_face(ctx, eid, user_sig_id);
        let passed = &args[..crate::ast::source_argc(ctx.ast, eid, args)];
        return Some(lower_variadic_call(ctx, &info, ret_ty, passed));
    }

    let env_ptr = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(info.ty, Operand::Value(info.slot), 0),
        info.ty,
        None,
    );
    // RFC 20260722-find-miss chunk C — calling a find/findLast miss
    // binding must be a catchable TypeError (bun: not a function),
    // not a jump through bytes past the sentinel header. No-op for
    // plain bindings.
    crate::ssa_lower_nullable_guard::emit_undefable_heap_guard(
        ctx,
        callee,
        &Operand::Value(env_ptr),
    );
    let fn_ptr = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::Ptr, Operand::Value(env_ptr), CLOSURE_FN_ADDR_OFF),
        Type::Ptr,
        None,
    );
    // Prepend Type::Ptr to the user-facing param list to get the
    // underlying signature with the env first.
    // RFC 20260717-fnexpr-this-channel knife 2W cut 2 — a promoted
    // mixed-profile fn-expr binding (face reads + direct calls) has
    // the `__this: any` param after `__env` in its native ABI; the
    // binding's Type::Closure sig sheds it (ssa_lower_closure hidden
    // skip), so a direct call re-inserts the slot with a boxed
    // `undefined` (strict-mode call-site `this`, §10.2.1.2).
    let needs_this = ctx.ast.is_fnexpr_recv_use(callee);
    let gate_reachable = recv_gate_reachable(ctx, info.slot);

    let (user_params, ret_ty) = ctx.fn_sigs[user_sig_id.0 as usize].clone();
    let mut env_first_params = Vec::with_capacity(user_params.len() + 3);
    env_first_params.push(Type::Ptr);
    // RFC 20260810-indirect-argc-abi S1 — the hidden I64
    // `__torajs_argc` sits at ABI position 1 of every `__env`-first
    // entry (JSC callframe-header shape).
    env_first_params.push(Type::I64);
    if needs_this {
        env_first_params.push(Type::Any);
    }
    env_first_params.extend(user_params.iter().copied());
    let env_first_sig = intern_fn_sig(ctx.fn_sigs, env_first_params, ret_ty);

    // P0.5 mirror — Type::Any param boxes the concrete arg.
    // S126-3 see direct fn-call P0.9 in ssa_lower.
    let mut argv: Vec<Operand> = Vec::with_capacity(args.len() + 4);
    argv.push(Operand::Value(env_ptr));
    // S1 argc slot — the REAL user argument count (beyond-arity args
    // included; they're evaluated but never enter argv; default pads not).
    let argc = crate::ast::source_argc(ctx.ast, eid, args);
    argv.push(Operand::ConstI64(argc as i64));
    let mut temps = crate::ssa_lower_call_arg_temps::ArgTemps::new();
    // An explicit `.call`/`.apply` thisArg evaluates unconditionally
    // (§20.2.3.3 step order) and boxes for the `__this` slot; the
    // callee's param is a +0 borrow, so a fresh-owned thisArg
    // releases after the call like every other arg (chunk-569 SHARE
    // contract).
    let this_box = this_arg.map(|t| {
        let raw = ctx.lower_expr(t);
        temps.push(ctx, t, raw);
        crate::ssa_lower_call_arg_conv::emit_arg_conv(ctx, Type::Any, t, raw, &mut temps.coerce)
    });
    let mut gate_recv_box: Option<Operand> = None;
    if needs_this {
        // Statically promoted — the box (or the `undefined` seed)
        // rides argv directly.
        let boxed = this_box.unwrap_or_else(|| {
            let undef_box = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::BoxAny(5, Operand::ConstI64(0)),
                Type::Any,
                None,
            );
            Operand::Value(undef_box)
        });
        argv.push(boxed);
    } else {
        // 398-06 — the gate's recv arm consumes the box; the plain
        // arm discards it (a plain body never reads `this`, so the
        // receiver has no observable face there).
        gate_recv_box = this_box;
    }
    // RFC 20260810-indirect-argc-abi S3.4 — the length-only tier's
    // second argc push (into an injected injected argc user
    // slot) retired with the injection: every env-first reader now
    // rides the S1 hidden argc pushed above. Args beyond the declared
    // list still lower (ES §13.3.6.1 ArgumentListEvaluation side
    // effects) but don't enter argv.
    for (i, a) in args.iter().enumerate() {
        // Chunk 641 — empty `[]` arg allocs with the param's layout.
        let raw = ctx
            .try_lower_empty_array_arg(*a, user_params.get(i))
            .unwrap_or_else(|| ctx.lower_expr(*a));
        // Chunk 569 — snapshot pre-box owned temps for the
        // post-call release; borrow-shape args pass +0 and keep
        // their stake (no inc: the body never drops params, no
        // consume: TS args share).
        temps.push(ctx, *a, raw);
        if i >= user_params.len() {
            continue; // beyond-arity: evaluated, value unused
        }
        // RFC 20260707 chunk 626 — typed array into an Arr<Any>
        // param marks the block's elem kind (T-11 call-boundary
        // widen; self-gating no-op for other type pairs).
        if let Some(p) = user_params.get(i) {
            ctx.mark_arr_arg_for_any_param(*p, &raw);
        }
        // This lane used to spell the conversions out itself, and it
        // only ever carried the Any directions — so an I64 arg into a
        // param some other call site widened to F64 went in raw:
        // `const f = (b: number) => …; f(6.5); f(2)` printed 6.5
        // twice, the callee reading integer bits out of an f64 slot.
        let converted = match user_params.get(i) {
            Some(&p) => {
                crate::ssa_lower_call_arg_conv::emit_arg_conv(ctx, p, *a, raw, &mut temps.coerce)
            }
            None => raw,
        };
        argv.push(converted);
    }
    // T-28 — missing trailing Any args pad with ANY_UNDEF (checker
    // recorded arity_pad_count); without the pad the CallIndirect
    // argv is shorter than env_first_sig and the callee reads
    // garbage registers (RC-4 arguments-object SIGSEGV).
    crate::ssa_lower_call_terminal::pad_trailing_undef(ctx, eid, &user_params, &mut argv);
    let result = if needs_this || !gate_reachable {
        // Statically promoted, or no promoted closure exists in the
        // whole program — the single-path emit, exactly as before
        // the gate existed.
        emit_static_indirect_call(ctx, env_first_sig, fn_ptr, argv, ret_ty)
    } else {
        // 398-06 — the slot may still HOLD a promoted closure (the
        // value flowed through a field or an alias); runtime
        // FLAG_CLOSURE_RECV_FIRST gate (doc on
        // `ssa_lower_call_recv_gate`).
        let seed = match gate_recv_box {
            Some(b) => crate::ssa_lower_call_recv_gate::RecvSeed::Boxed(b),
            None => crate::ssa_lower_call_recv_gate::RecvSeed::Undef,
        };
        crate::ssa_lower_call_recv_gate::emit_indirect_call_recv_gated(
            ctx,
            &Operand::Value(env_ptr),
            Operand::Value(fn_ptr),
            env_first_sig,
            argv,
            seed,
            ret_ty,
        )
    };
    // bug-327 C2.5 — indirect targets are unknown statically;
    // propagate a pending throw the same way direct user-fn calls do.
    temps.check_and_release(ctx);
    Some(result.unwrap_or(Operand::ConstPtrNull))
}

/// RFC 20260708-variadic — the boxed-dual-entry call lane for a
/// `(...args: E[]) => R`-typed binding. Args box into the shared
/// `pack_any_argv` ledger; the runtime `closure_call_variadic`
/// invokes the callee's `__boxed_<name>` adapter with the REAL argc
/// (a missing adapter answers a catchable TypeError). The Any
/// result coerces to the sig's fixed-prefix return type; heap-typed
/// returns transfer the box's +1 owned cell out via pointer unbox.
/// Resolve the callee Ident to its Closure-typed slot info — a
/// local, or (RFC 20260709-closure-global chunk 1) a module-level
/// closure binding (`const add = (a, b) => a + b` read from a
/// named-fn body) materialized from the global ref; the rest of the
/// lane (env load / argc / arg boxing / CallIndirect) is
/// shape-identical for both.
/// Rotation 365 — a TOP-LEVEL argv-face binding resolves through the
/// globals fallback, not `ctx.locals`, so the let-decl lane that
/// fills `variadic_locals` never saw it (a promoted binding has no
/// LetDecl lowering in the calling fn). `closure_argv_locals` is the
/// argv chain's own binding-name record and names exactly the
/// bindings whose lifted body grew the argc/argv slots — a raw
/// declared-sig dispatch on one of those reads its argv param off an
/// arg value (the knife-7 SIGSEGV shape). The locals miss is what
/// scopes the name key: a fn-local binding of the same name shadows
/// the global and keeps its own route.
/// The single-path env-first `CallIndirect` — the statically-promoted
/// emit, exactly as it read before the 398-06 recv gate split the
/// call tail into two shapes. `None` for a `Void` return.
fn emit_static_indirect_call(
    ctx: &mut LowerCtx<'_>,
    sig: crate::ssa::SigId,
    fn_ptr: crate::ssa::ValueId,
    argv: Vec<Operand>,
    ret_ty: Type,
) -> Option<Operand> {
    if ret_ty == Type::Void {
        ctx.f.append_void(
            ctx.cur_block,
            InstKind::CallIndirect(sig, Operand::Value(fn_ptr), argv),
        );
        return None;
    }
    let v = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::CallIndirect(sig, Operand::Value(fn_ptr), argv),
        ret_ty,
        None,
    );
    Some(Operand::Value(v))
}

pub(crate) fn resolve_closure_binding(
    ctx: &mut LowerCtx<'_>,
    callee_name: &str,
) -> Option<crate::ssa_lower::LocalInfo> {
    if let Some(i) = ctx.locals.get(callee_name).copied() {
        return Some(i);
    }
    let Some(&Type::Closure(sig)) = ctx.globals.get(callee_name) else {
        return None;
    };
    let g = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::GlobalRef(callee_name.to_string()),
        Type::Ptr,
        None,
    );
    Some(crate::ssa_lower::LocalInfo {
        slot: g,
        ty: Type::Closure(sig),
        moved: false,
        borrowed: true,
        boxed: false,
        scope_depth: 0,
    })
}

fn lower_variadic_call(
    ctx: &mut LowerCtx<'_>,
    info: &crate::ssa_lower::LocalInfo,
    ret_ty: Type,
    args: &[ExprId],
) -> Operand {
    let env_ptr = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(info.ty, Operand::Value(info.slot), 0),
        info.ty,
        None,
    );
    let packed = crate::ssa_lower_any_method_call::pack_any_argv(ctx, args);
    let argc = args.len() as i64;
    emit_variadic_call_ret(ctx, Operand::Value(env_ptr), None, packed, argc, ret_ty)
}

/// Shared boxed-dual-entry emit for a variadic-annotated callable
/// slot — the local-binding arm above and the struct-field
/// member-call arm ([`crate::ssa_lower_call_struct_method_dispatch`])
/// both land here once they've loaded the closure env.
pub(crate) fn emit_variadic_boxed_call(
    ctx: &mut LowerCtx<'_>,
    env_ptr: Operand,
    user_sig_id: crate::ssa::SigId,
    args: &[ExprId],
) -> Operand {
    let packed = crate::ssa_lower_any_method_call::pack_any_argv(ctx, args);
    emit_variadic_call_conv(ctx, env_ptr, None, packed, args.len() as i64, user_sig_id)
}

/// The call + return-conversion half of the boxed variadic dispatch,
/// shared by the ExprId-packing entry above and the value-packing
/// HOF-loop entry ([`crate::ssa_lower_call_arr_ho_loop`]'s argv-face
/// downgrade, rotation 363): `closure_call_variadic(env, argv, argc)`
/// → release the slots the packer boxed → throw check → unbox per
/// the callee's declared return type. With `this_arg` the call rides
/// `closure_call_with_this(env, this, argv, argc)` — the explicit-
/// receiver twin — so a promoted callee gets the caller's receiver
/// rather than the `undefined` the receiver-less kernel seeds.
pub(crate) fn emit_variadic_call_conv(
    ctx: &mut LowerCtx<'_>,
    env_ptr: Operand,
    this_arg: Option<Operand>,
    packed: crate::ssa_lower_any_argv::AnyArgv,
    argc: i64,
    user_sig_id: crate::ssa::SigId,
) -> Operand {
    let (_, ret_ty) = ctx.fn_sigs[user_sig_id.0 as usize];
    emit_variadic_call_ret(ctx, env_ptr, this_arg, packed, argc, ret_ty)
}

/// [`emit_variadic_call_conv`] with the return type to convert to
/// given by the caller.
fn emit_variadic_call_ret(
    ctx: &mut LowerCtx<'_>,
    env_ptr: Operand,
    this_arg: Option<Operand>,
    packed: crate::ssa_lower_any_argv::AnyArgv,
    argc: i64,
    ret_ty: Type,
) -> Operand {
    let call = match this_arg {
        Some(this) => InstKind::Call(
            ctx.intrinsics.closure_call_with_this,
            vec![
                env_ptr,
                this,
                Operand::Value(packed.argv),
                Operand::ConstI64(argc),
            ],
        ),
        None => InstKind::Call(
            ctx.intrinsics.closure_call_variadic,
            vec![
                env_ptr,
                Operand::Value(packed.argv),
                Operand::ConstI64(argc),
            ],
        ),
    };
    let result = ctx.f.append_inst(ctx.cur_block, call, Type::Any, None);
    packed.release(ctx);
    ctx.emit_throw_check(None);
    coerce_any_result(ctx, result, ret_ty)
}

/// Coerce an Any-boxed call result to the callee's declared return
/// type — shared by the boxed variadic dispatch above and the
/// recv-gate's runtime arm ([`crate::ssa_lower_call_recv_gate`]),
/// both of which come home through a `-> Any` kernel.
pub(crate) fn coerce_any_result(
    ctx: &mut LowerCtx<'_>,
    result: crate::ssa::ValueId,
    ret_ty: Type,
) -> Operand {
    match ret_ty {
        // A discarded void result and a true Any consumer both take
        // the box as-is (undefined box for void bodies).
        Type::Any | Type::Void => Operand::Value(result),
        Type::F64 => Operand::Value(ctx.f.append_inst(
            ctx.cur_block,
            InstKind::Call(ctx.intrinsics.any_to_number, vec![Operand::Value(result)]),
            Type::F64,
            None,
        )),
        // Width-narrowed number returns truncate toward zero — the
        // same documented width-vs-any boundary as the boxed-entry
        // param unbox.
        Type::I64 | Type::I32 => {
            let d = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::Call(ctx.intrinsics.any_to_number, vec![Operand::Value(result)]),
                Type::F64,
                None,
            );
            Operand::Value(ctx.f.append_inst(
                ctx.cur_block,
                InstKind::FpToSi(Operand::Value(d)),
                Type::I64,
                None,
            ))
        }
        Type::Bool => Operand::Value(ctx.f.append_inst(
            ctx.cur_block,
            InstKind::Call(ctx.intrinsics.any_to_bool, vec![Operand::Value(result)]),
            Type::Bool,
            None,
        )),
        // Heap-typed returns (Str / Arr / Obj / …): the adapter
        // boxed the body's +1 owned cell (tag 4); unboxing the
        // pointer bits transfers that reference — the NaN-box is a
        // value, not a separate heap object, so there is nothing
        // else to release.
        other if other.is_refcounted() => {
            let raw = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::Call(ctx.intrinsics.any_unbox_value, vec![Operand::Value(result)]),
                Type::I64,
                None,
            );
            Operand::Value(ctx.f.append_inst(
                ctx.cur_block,
                InstKind::IntToPtr(Operand::Value(raw)),
                other,
                None,
            ))
        }
        other => panic!(
            "not yet supported: ssa-lower: variadic call return type {other:?} \
             (RFC 20260708-variadic chunk 3)"
        ),
    }
}
