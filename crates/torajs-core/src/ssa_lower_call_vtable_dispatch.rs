//! Virtual dispatch of the synthetic `__dispatch_<M>` call via vtable.
//!
//! Desugar rewrites `obj.M()` (for chain methods) into a call to the
//! synthetic `__dispatch_<M>(obj, args)`. This arm bypasses that
//! stub: load the receiver's vtable_ptr at `OBJ_VTABLE_OFF`, load the
//! slot at `method_index[M] * 8`, add the vtable base back (slots are
//! `fn - table` relative offsets since r506 — the LLVM / Swift
//! relative-vtables shape, which is what keeps the table fixup-free
//! and in `__TEXT`), and `CallIndirect` through it. O(1) regardless
//! of inheritance depth — replaces the prior O(chain depth)
//! tag-switch cascade.
//!
//! The return type + signature are resolved from the base owner's
//! `__cm_<base>__<M>` fn. Every override shares the signature
//! (Liskov: subclass `__cm` has the same param + return shape as the
//! base). Args share: non-Copy idents pass as +0 borrows and keep
//! their stake; owned-shape temps release after the call.
//!
//! Returns `None` when the callee is no `__dispatch_<M>`, `M` has no
//! owners or slot, or no slot signature resolves (a generic base owner
//! whose mono the checker never retargeted takes the plain call lanes).

use crate::ast::{Expr, ExprId};
use crate::ssa::{BinOp as SsaBinOp, InstKind, Operand, Type};
use crate::ssa_lower::{LowerCtx, OBJ_VTABLE_OFF};

pub(crate) mod by_name;
pub(crate) mod cell_guard;
mod devirt;
mod may_throw;
mod slot_head;
pub(crate) mod vd;
pub(crate) mod vd_bind;
pub(crate) mod widened;

pub(crate) use by_name::{applies as by_name_applies, emit as by_name_emit};
use devirt::devirt_target;
pub(crate) use devirt::overridden_below;
pub(crate) use may_throw::slot_names;
pub(crate) use slot_head::SlotHead;

pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    callee: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    let Expr::Ident(callee_name) = ctx.ast.get_expr(callee) else {
        return None;
    };
    let callee_name = callee_name.clone();
    let method_name = (callee_name.strip_prefix("__dispatch_")).filter(|_| !args.is_empty())?;
    // an any-widen retarget whose receiver runs one body splits as a direct call
    let wide = widened::plan(ctx, eid, args[0], method_name);
    if let Some(widened::Wide::One(_)) = wide {
        return None;
    }
    // The base owner's fn supplies the shared slot signature (Liskov:
    // every override matches it). A GENERIC base's bare `__cm_` name
    // never enters fn_table (pass 1 skips type_params carriers) — but
    // the checker retargeted THIS call to the dispatcher's mono
    // (`__dispatch_<M>$$<suffix>`), and the same suffix names the base
    // impl's specialization, which the stub-body recheck seeded. Both
    // misses → None: the call falls through to the plain generic-fn
    // lane (the retargeted stub — static forwarding, no vtable), the
    // honest degradation over a panic.
    let suffix = ctx
        .call_retargets
        .get(&eid)
        .and_then(|r| r.strip_prefix(callee_name.as_str()))
        .unwrap_or("")
        .to_string();
    let open = vd::open_class(ctx, args[0], &suffix);
    let (owners, method_idx) = vd::owners_and_slot(ctx, open.as_deref(), method_name)?;
    // Devirtualization fast path — the receiver's STATIC class with
    // no method-declaring descendant makes the slot invariant across
    // every possible dynamic type (closed world: `method_owners`
    // lists every declarer), so the call goes direct — no vtable
    // load, and the inliner may inline it. A declaring descendant keeps the
    // polymorphic CallIndirect below.
    let devirt = devirt_target(ctx, args[0], method_name, &suffix, &owners);
    // Both resolutions happen BEFORE lowering args — a `?` after
    // lowering would hand the fallback lane already-emitted effects.
    // A method body registers its signature with its name, so a
    // devirtualized target always has one.
    let (direct_fid, sig_id, ret_ty) = match devirt {
        Some(fid) => (
            Some(fid),
            *ctx.fn_sig_ids.get(&fid)?,
            ctx.f_ret_type_hint(fid),
        ),
        None => {
            let base = (method_name, owners[0].as_str(), suffix.as_str());
            let (base_fid, sig) = vd::base_body(ctx, open.as_deref(), base)?;
            (None, sig, ctx.f_ret_type_hint(base_fid))
        }
    };
    let by_clone = matches!(wide, Some(widened::Wide::ByName(_)));
    let any_ret = by_name::any_receiver(ctx, eid, args[0], method_name, ret_ty);
    if by_clone
        || any_ret.is_some()
        || direct_fid.is_none() && by_name::applies(ctx, args[0], method_name, Some(sig_id))
    {
        let wide_ret = (wide.as_ref()).map(|w| ctx.f_ret_type_hint(w.head()));
        let ret_ty = any_ret.or(wide_ret).unwrap_or(ret_ty);
        return Some(by_name::emit_call(ctx, eid, args, method_name, ret_ty));
    }
    // every body the slot resolves to is a user method
    let mut holds = crate::ssa_lower::call_hold::Holds::default();
    // the owned temps below release after the call; a throw in a later
    // argument or in the body reached drops them on the way out
    let mut arg_toks: Vec<usize> = Vec::new();
    let mut arg_ops: Vec<Operand> = Vec::with_capacity(args.len());
    let rows = wide.and_then(widened::Wide::into_rows);
    // through an open class, the declaration the module binds at its end
    let vd = (open.filter(|_| rows.is_none())).and_then(|c| vd::decl(ctx, &c, method_name, sig_id));
    let param_sig = rows
        .as_ref()
        .map_or(Some(sig_id), |r| ctx.fn_sig_ids.get(&r.head).copied());
    let param_tys = param_sig
        .map(|sig| ctx.fn_sigs[sig.0 as usize].0.clone())
        .unwrap_or_default();
    for (i, a) in args.iter().enumerate() {
        let v = ctx.lower_indirect_arg(*a, param_tys.get(i), (ctx.expr_types.get(&callee), i));
        if let Some((op, ty)) = ctx.throw_temp_of(*a, &v) {
            arg_toks.push(ctx.push_throw_temp(op, ty));
        }
        holds.take(ctx, *a, v);
        arg_ops.push(v);
    }
    let owned_temps: Vec<(usize, Operand)> = args
        .iter()
        .zip(arg_ops.iter())
        .enumerate()
        .filter(|(_, (a, _))| ctx.expr_owned_shape(**a))
        .map(|(i, (_, op))| (i, *op))
        .collect();
    // packed before the pad below aligns the list to the signature
    let row = format!("__cm_{}__{method_name}", owners[0]);
    let head = SlotHead::of(ctx, eid, &row, (args, &arg_ops), 1);
    // §10.2.11 — an argument the call omits is `undefined`, and the
    // slot's row reads its parameter register either way. Every other
    // call lane routes through this pad; this one handed the callee a
    // short argv, so the missing register held whatever the caller
    // left there (`x.f(1)` on `f(x, y)` printed `object null` for one
    // row and a garbage any-tag for the next). owned_temps is built
    // first so its indices still address real arguments.
    crate::ssa_lower_call_terminal::pad_trailing_undef(ctx, eid, &param_tys, &mut arg_ops);
    // S2.42's twin, one lane over. This one also handed every argument
    // verbatim while its siblings route through the `arg_conv`
    // contract, so an i64 reaching an unannotated (`any`) parameter
    // arrived as raw bits: `class A { f(x) { return x } }` called
    // through the slot with `2` printed `null`. The signature is
    // receiver-first and so is `args` here, so both start at 1 (past
    // the slot's hidden argc and argv, when it carries them).
    let user_at = 1 + head.width();
    let coerce_owned = crate::ssa_lower_call_terminal_coerce::coerce_args_by_param_tys(
        ctx,
        param_tys.get(user_at..).unwrap_or(&[]),
        args.get(1..).unwrap_or(&[]),
        arg_ops.get_mut(1..).unwrap_or(&mut []),
    );
    head.insert(&mut arg_ops);
    let slot = (direct_fid.or(vd), method_idx, sig_id, ret_ty);
    let written = written_args(ctx, eid, args, 1).map(|n| user_at..user_at + n);
    let miss = (rows.is_none().then_some(written).flatten()).map(|r| (method_name, r));
    // a throwing override reaches the caller's handler: the stub's name
    // is never may-throw (it only forwards), so the check keys on every
    // body the slot can resolve to at or below the static class
    let names = slot_names(ctx, args[0], method_name, &suffix, &owners);
    let bodies = ctx.slot_of(&names);
    let typed = move |ctx: &mut LowerCtx<'_>, argv| {
        let (v, group) = typed_call(ctx, slot, (argv, bodies), miss.clone());
        (v, Some(group))
    };
    let (r, group) = match &rows {
        Some(w) => widened::emit(ctx, eid, w, arg_ops, typed),
        None => typed(ctx, arg_ops),
    };
    let group = group.expect("the typed call is one");
    // another module can still bind a body to the open class's
    // declaration, so the check after its call always stays
    if vd.is_some() {
        ctx.check_always(group, None);
    } else {
        let mut asks = rows.map_or_else(Vec::new, |w| w.asks());
        asks.extend(crate::ssa_lower::throw_calls::ask_names(&names));
        ctx.check_pending(group.asking(asks), None);
    }
    for t in arg_toks {
        ctx.pop_throw_temp(t);
    }
    holds.release(ctx);
    for (op, ty) in coerce_owned {
        ctx.emit_drop_value(op, ty);
    }
    for (i, op) in owned_temps {
        ctx.release_owned_temp(args[i], &op);
    }
    Some(r)
}

/// The typed call of a slot: direct to `fid` when the receiver's class
/// settles it, otherwise through the vtable slot `idx`.
fn typed_call(
    ctx: &mut LowerCtx<'_>,
    (fid, idx, sig, ret_ty): (Option<crate::ssa::FuncId>, u32, crate::ssa::SigId, Type),
    (argv, bodies): (Vec<Operand>, crate::ssa::Callee),
    miss: Option<(&str, std::ops::Range<usize>)>,
) -> (Operand, crate::ssa::CallGroup) {
    match fid {
        Some(fid) => {
            let (v, group) = ctx.call_user(fid, argv, Some(ret_ty)).split();
            (Operand::Value(v), group)
        }
        None => {
            let miss = miss.map(|(m, r)| cell_guard::Miss::Method(m, r));
            emit_vtable_call(ctx, (idx, sig), ret_ty, (argv, bodies), miss)
        }
    }
}

/// How many of `args[from..]` the call `eid` wrote (not the callee's
/// padded defaults), when the any lane can be handed them one by one:
/// no spread and no rest tail packed into one array.
pub(crate) fn written_args(
    ctx: &LowerCtx<'_>,
    eid: ExprId,
    args: &[ExprId],
    from: usize,
) -> Option<usize> {
    let ast = ctx.ast;
    if ast.rest_packed_sites.contains_key(&eid) {
        return None;
    }
    let n = crate::ast::source_argc(ast, eid, args).min(args.len());
    let written = args.get(from..n).unwrap_or(&[]);
    let spread = |e: &ExprId| {
        matches!(ast.get_expr(*e), Expr::Spread { .. }) || ast.rest_packed_from.contains(e)
    };
    (!written.iter().any(spread)).then_some(written.len())
}

/// The slot call itself: load the receiver's vtable, load the
/// relative slot, add the table base back, `CallIndirect`. `argv[0]`
/// is the receiver. Shared with the sibling-dispatch lane, whose
/// Member-shape sites reach the same slot when the static class has
/// an overriding descendant.
///
/// A receiver lowered as `any` is tested first when `miss` says how a
/// non-cell reads instead ([`cell_guard`]); any other receiver takes
/// the slot call alone.
pub(crate) fn emit_vtable_call(
    ctx: &mut LowerCtx<'_>,
    (method_idx, sig_id): (u32, crate::ssa::SigId),
    ret_ty: Type,
    (argv, bodies): (Vec<Operand>, crate::ssa::Callee),
    miss: Option<cell_guard::Miss<'_>>,
) -> (Operand, crate::ssa::CallGroup) {
    let call = move |ctx: &mut LowerCtx<'_>, argv| {
        let (v, group) = slot_call(ctx, (method_idx, sig_id), ret_ty, argv, bodies);
        (Operand::Value(v), group)
    };
    match miss.filter(|m| cell_guard::applies(ctx, &argv, ret_ty, m)) {
        Some(m) => {
            let (recv, ops) = (argv[0], argv.clone());
            let slot = |ctx: &mut LowerCtx<'_>| call(ctx, argv);
            cell_guard::split(ctx, (recv, &ops), ret_ty, &m, slot)
        }
        None => call(ctx, argv),
    }
}

fn slot_call(
    ctx: &mut LowerCtx<'_>,
    (method_idx, sig_id): (u32, crate::ssa::SigId),
    ret_ty: Type,
    argv: Vec<Operand>,
    bodies: crate::ssa::Callee,
) -> (crate::ssa::ValueId, crate::ssa::CallGroup) {
    let recv = argv[0];
    let cur_block = ctx.cur_block;
    let vt = ctx.f.append_inst(
        cur_block,
        InstKind::Load(Type::Ptr, recv, OBJ_VTABLE_OFF),
        Type::Ptr,
        None,
    );
    let rel = ctx.f.append_inst(
        cur_block,
        InstKind::Load(Type::I64, Operand::Value(vt), (method_idx as u64) * 8),
        Type::I64,
        None,
    );
    let fn_ptr = ctx.f.append_inst(
        cur_block,
        InstKind::BinOp(SsaBinOp::Add, Operand::Value(vt), Operand::Value(rel)),
        Type::Ptr,
        None,
    );
    ctx.call_user_indirect((sig_id, Operand::Value(fn_ptr)), argv, Some(ret_ty), bodies)
        .split()
}
