//! Phase I.1 sibling-class static dispatch pulled out of
//! [`crate::ssa_lower::lower_expr_inner`] `Expr::Call` dispatch as
//! chunk-32 of the `Expr::Call` god-arm decomp (chunks 1-31 = ... +
//! WeakRef / WeakMap / WeakSet typed-receiver method dispatch).
//!
//! For methods declared on **unrelated classes** (no inheritance
//! relation, so no shared `__dispatch_<M>`), desugar leaves the
//! `Member`-call shape intact. We resolve the receiver's static
//! class from its struct id via `aliases` (`type Foo = { ... }` →
//! `Type::Obj(sid)`) and emit the matching `__cm_<C>__<M>` static
//! call. Pure name overlap across siblings is what makes this arm
//! distinct from the parent/child dispatch path: there's no
//! shared base, so we need static-call resolution rather than
//! virtual `__dispatch_<M>`.
//!
//! Rotation 507 — a name can be BOTH: overridden inside one
//! hierarchy and declared again by an unrelated class. Desugar keeps
//! such sites Member-shape (no `__dispatch_` stub — its `__this`
//! would have to fit two unrelated bases), so this lane is where
//! the static class is finally known: when a strict descendant of it
//! declares the method, the call reads the receiver's vtable slot
//! (`ast.method_index` carries every overridden name since 507)
//! with the static class's own resolved signature — Liskov holds
//! inside the hierarchy, and the unrelated declarer's row fills the
//! same slot with its own body. The old static resolution answered
//! `Base`'s body for a `Leaf` wearing a `Base` type as soon as an
//! unrelated `name()` existed.
//!
//! **P10.6-A3 throw-propagation** — sibling-class static dispatch
//! must run the same throw-propagation gate as the regular `Call`
//! path: a may-throw method (e.g. `Generator.prototype.throw`'s
//! `Stmt::Throw(__err)` body) sets `throw_active` inside the
//! callee, and without the post-call check the throw silently
//! fails to reach the caller's try/catch (no jump emitted to the
//! handler; the rest of the calling stmt continues as if no
//! throw happened).
//!
//! Returns `Some(op)` on hit; `None` on miss (callee not a
//! `Member`-call, method name not in any class's owner table,
//! receiver isn't `Type::Obj`, no alias resolves to the matching
//! sid + class_parents entry, or `__cm_<C>__<M>` doesn't exist
//! in `fn_table`) so the caller falls through to the next arm.

use crate::ast::{Expr, ExprId};
use crate::ssa::{Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_call_vtable_dispatch::widened::Wide;
use crate::ssa_lower_call_vtable_dispatch::{
    SlotHead, by_name_emit, cell_guard, emit_vtable_call, vd,
};

mod args;
pub(crate) mod crossing;
mod declaring;
mod own_defaults;
mod widened;

pub(crate) use own_defaults::{Fill, lower_call};

pub(crate) use declaring::declaring_class_fn;

/// The receiver's class name, the body `method` resolves to on it, and
/// that body's id; `None` when any of the three is missing.
fn resolve(
    ctx: &LowerCtx<'_>,
    recv_id: ExprId,
    method: &str,
) -> Option<(String, String, crate::ssa::FuncId)> {
    let cname = crate::ssa_lower_member_obj_field::class_name_of_expr(ctx, recv_id)?;
    let fn_name = declaring_class_fn(ctx, &cname, method)?;
    let fid = ctx.fn_table.get(&fn_name).copied()?;
    Some((cname, fn_name, fid))
}

pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    callee: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    let own = own_defaults::take(ctx, eid);
    let op = lower_member_call(ctx, eid, callee, args, own.as_ref());
    if op.is_none()
        && let Some(o) = own
    {
        ctx.proofs.own_default_calls.insert(eid, o);
    }
    op
}

fn lower_member_call(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    callee: ExprId,
    args: &[ExprId],
    own: Option<&own_defaults::Fill>,
) -> Option<Operand> {
    let Expr::Member { obj, name } = ctx.ast.get_expr(callee) else {
        return None;
    };
    // a receiver asserted out of `any` holds whatever the `any` held,
    // so even a method of one owner goes by name below (`boxed`)
    let asserted = crate::cm_demote::asserts_out_of_any(ctx.ast, ctx.expr_types, *obj);
    if !(asserted || lane_takes(ctx, name))
        || on_process(ctx, *obj)
        || on_global_stand_in(ctx, *obj)
    {
        return None;
    }
    let recv_id = *obj;
    let method_name = name.clone();
    let recv_op = ctx.lower_expr(recv_id);
    let recv_ty = ctx.operand_ty(&recv_op);
    // RFC 20260705 chunk 555 park protocol — every decline below this
    // point has already lowered (or consumed a parked) receiver, so it
    // must re-park the operand for the next dispatcher; dropping it
    // would re-evaluate a side-effecting receiver downstream.
    let boxed = recv_ty == Type::Any;
    if !boxed && !matches!(recv_ty, Type::Obj(_)) {
        ctx.redispatch_lowered = Some((recv_id, recv_op));
        return None;
    }

    // Dispatch on the receiver's NAME: the layout id is shared by every
    // same-shaped class (and by a plain object literal), so a reverse
    // lookup by shape answered whichever class registered first.
    let Some((cname, fn_name, fid)) = resolve(ctx, recv_id, &method_name) else {
        ctx.redispatch_lowered = Some((recv_id, recv_op));
        return None;
    };
    // the any lane binds an omitted argument itself and counts what it
    // is handed, so a by-name call takes only the arguments the source wrote
    let passed = &args[..crate::ast::source_argc(ctx.ast, eid, args)];
    // a class-typed receiver held in an any goes by name
    if boxed {
        return crossing::boxed(ctx, (&cname, &method_name), (recv_id, recv_op), passed, fid);
    }
    // Polymorphic below the static class → the slot; otherwise the
    // resolved body is the only one an instance can be wearing.
    let owners = ctx
        .ast
        .method_owners
        .get(&method_name)
        .cloned()
        .unwrap_or_default();
    let slot =
        ctx.ast.method_index.get(&method_name).copied().filter(|_| {
            crate::ssa_lower_call_vtable_dispatch::overridden_below(ctx, &cname, &owners)
        });

    let site = ctx.fn_sig_ids.get(&fid).copied();
    let crossing = crossing::plan(ctx, slot.is_some(), &cname, &method_name, (&fn_name, fid));
    let wide =
        crate::ssa_lower_call_vtable_dispatch::widened::plan(ctx, eid, recv_id, &method_name);
    if matches!(crossing, Some(crossing::Plan::ByName)) || matches!(wide, Some(Wide::ByName(_))) {
        let (names, site) = ((cname.as_str(), method_name.as_str()), (recv_id, recv_op));
        let answer = wide.as_ref().map_or(fid, Wide::head);
        return Some(crossing::by_name(ctx, names, site, passed, answer));
    }
    if slot.is_some()
        && crate::ssa_lower_call_vtable_dispatch::by_name_applies(ctx, recv_id, &method_name, site)
    {
        let ret_ty = ctx.f_ret_type_hint(fid);
        let site = (recv_id, recv_op);
        return Some(by_name_emit(ctx, site, &method_name, passed, ret_ty));
    }
    // a call retargeted to the any-widen clone of the body splits on its arguments
    let one = slot.is_none() && crossing.is_none();
    let (rows, clone) = widened::faces(ctx, eid, wide, (&fn_name, one));
    let param_tys: Vec<Type> = match ctx.fn_sig_ids.get(&clone.unwrap_or(fid)).copied() {
        Some(sig_id) => ctx.fn_sigs[sig_id.0 as usize].0.clone(),
        None => Vec::new(),
    };
    // A rest-declaring callee takes ONE array where this lane used to
    // hand it a register per argument — see
    // `ssa_lower_call_sibling_rest`, which is where the packing every
    // other direct call site gets at AST level happens for this one.
    // Both questions are asked before an argument is lowered: the
    // decline protocol re-parks only the receiver.
    let tail_at = ctx.ast.rest_arg_prefix.get(&fn_name).copied();
    if let Some(n) = tail_at
        && !crate::ssa_lower_call_sibling_rest::packable(ctx, param_tys.get(n + 1))
    {
        ctx.redispatch_lowered = Some((recv_id, recv_op));
        return None;
    }
    // §10.2.11 — the call may stop short of the fixed prefix, and then
    // the tail begins where the arguments ran out rather than where the
    // declaration says: what is missing is fixed positions, which bind
    // undefined below, and a tail that was never reached is empty.
    let tail_from = tail_at.map_or(args.len(), |n| n.min(args.len()));
    let head = &args[..tail_from];
    // the sig is receiver-first: user args align to params[1..], past the
    // slot's hidden argc and argv when it carries them
    let at = 1 + SlotHead::width_of(ctx, &fn_name);
    let user_tys = param_tys.get(at..).unwrap_or(&[]);
    let (mut arg_ops, temps) = args::lower(ctx, (recv_id, recv_op), (callee, head), user_tys);
    // S2.42 (rotation 240) — this lane handed every argument verbatim
    // while all its sibling call lanes route through the `arg_conv`
    // contract; an i64 into the callee's Any param arrived as raw
    // bits (two `function*` decls make `next` a sibling-owned name,
    // so `g.next(42)` came through here and the generator's
    // resumption value read back as a garbage NaN-box).
    let hidden = SlotHead::of(ctx, eid, &fn_name, (head, &arg_ops), 0);
    debug_assert_eq!(at, 1 + hidden.width());
    let mut coerce_owned = own_defaults::convert(ctx, own, user_tys, head, &mut arg_ops);
    if let Some(n) = tail_at {
        // The missing fixed positions sit BETWEEN the given arguments
        // and the tail (`param_tys[n + 1]`, past the receiver), so each
        // takes its parameter's undefined before the tail is packed.
        let fixed = &param_tys[..n + 1];
        crate::ssa_lower_call_terminal::pad_undef_tail(ctx, fixed, n - tail_from, &mut arg_ops);
        let (op, temp) = crate::ssa_lower_call_sibling_rest::pack(
            ctx,
            &args[tail_from..],
            param_tys.get(n + 1).copied(),
        );
        arg_ops.push(op);
        coerce_owned.push(temp);
    }
    let mut argv: Vec<Operand> = Vec::with_capacity(arg_ops.len() + 1);
    argv.push(recv_op);
    argv.extend(arg_ops);
    let row = (fn_name.as_str(), param_tys.as_slice(), at);
    let own = own_defaults::pad(ctx, (eid, own, tail_at.is_some()), row, hidden, &mut argv);
    let typed_tys = widened::typed_sig(ctx, fid);
    let own = match clone {
        Some(_) => widened::clone_own(ctx, own, &typed_tys, &mut argv),
        None => own,
    };
    // through an open class, the declaration the module binds at its end
    let slotted = slot.is_some() && rows.is_none() && clone.is_none();
    let vd = vd::member_decl(ctx, (&cname, &method_name, &fn_name), slotted, fid);
    let written = (tail_at.is_none())
        .then(|| crate::ssa_lower_call_vtable_dispatch::written_args(ctx, eid, args, 0))
        .flatten();
    let miss = written.map(|n| (method_name.clone(), at..at + n));
    let typed = move |ctx: &mut LowerCtx<'_>, argv: Vec<Operand>| {
        let ret_ty = ctx.f_ret_type_hint(fid);
        let miss = (miss.as_ref()).map(|(m, r)| cell_guard::Miss::Method(m, r.clone()));
        match (slot, ctx.fn_sig_ids.get(&fid).copied(), vd) {
            (_, _, Some(d)) => {
                let (v, group) = vd::call(ctx, d, argv, ret_ty);
                ctx.check_always(group, None);
                Operand::Value(v)
            }
            (Some(idx), Some(sig_id), None) => {
                // Any body the slot can resolve to at or below the static
                // class may be the one that throws.
                let names: Vec<String> = (owners.iter())
                    .filter(|o| {
                        crate::ast::method_owner_is_in_chain(&ctx.ast.class_parents, &cname, o)
                    })
                    .map(|o| format!("__cm_{o}__{method_name}"))
                    .chain(std::iter::once(fn_name.clone()))
                    .collect();
                let bodies = ctx.slot_of(&names);
                let (v, group) = emit_vtable_call(ctx, (idx, sig_id), ret_ty, (argv, bodies), miss);
                let asks = crate::ssa_lower::throw_calls::ask_names(&names);
                ctx.check_pending(group.asking(asks), None);
                v
            }
            _ => {
                let (v, group) =
                    crossing::call(ctx, crossing, (&fn_name, fid), (argv, own), ret_ty);
                ctx.check_pending(group, None);
                Operand::Value(v)
            }
        }
    };
    let v = match (rows, clone) {
        (Some(w), _) => {
            // the typed face checks its own calls
            let face = |ctx: &mut LowerCtx<'_>, a| (typed(ctx, a), None);
            widened::slot_call(ctx, eid, w, argv, face)
        }
        (None, Some(c)) => widened::call_clone(ctx, eid, c, argv),
        _ => typed(ctx, argv),
    };
    temps.release(ctx, coerce_owned);
    Some(v)
}

/// Whether this lane resolves `.name(…)` on a class-typed receiver: a
/// name several classes declare, or, once some class takes another
/// class's instances, a single owner's name the checker kept in member
/// shape for a receiver that may hold one of them.
pub(crate) fn lane_takes(ctx: &LowerCtx<'_>, name: &str) -> bool {
    ctx.ast.method_owners.contains_key(name) || !ctx.ast.class_crossings.is_empty()
}

/// Whether `recv` is `process` or one of its members: no class instance,
/// and a path the namespace-method lane lowers without reading it as a
/// value (`process.stdout.write(s)` while two classes own `write`).
fn on_process(ctx: &LowerCtx<'_>, recv: ExprId) -> bool {
    let recv = match ctx.ast.get_expr(recv) {
        Expr::Member { obj, .. } => *obj,
        _ => recv,
    };
    matches!(ctx.ast.get_expr(recv), Expr::Ident(n) if crate::modules::load_builtin::is_process(n))
}

/// Whether `recv` is a global the checker types as a stand-in object
/// (`performance`, a native `Response` cell): no class instance, and its
/// methods lower by name without reading it as a value
/// (`performance.now()` while two classes own `now`).
fn on_global_stand_in(ctx: &LowerCtx<'_>, recv: ExprId) -> bool {
    matches!(
        ctx.expr_types.get(&recv),
        Some(crate::check::Type::Object(_))
    )
}
