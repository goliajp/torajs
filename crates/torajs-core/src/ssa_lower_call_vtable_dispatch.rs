//! T-24 virtual-dispatch interception via vtable — `__dispatch_<M>`
//! synthetic call pulled out of [`crate::ssa_lower::lower_expr_inner`]'s
//! `Expr::Call` god-arm as chunk-43 of the decomp (chunks 1-42 = ...
//! + P3.struct-method-dispatch).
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
//! base). Args SHARE (chunk 569): non-Copy idents pass as +0
//! borrows and keep their stake — the historical blanket consume
//! orphaned every fresh-binding arg (32B/iter leak, probe-proven);
//! owned-shape temps release after the call (call_terminal mirror).
//!
//! Returns `Some(op)` on hit; `None` on miss (callee not an
//! `Ident("__dispatch_<M>")`, `M` absent from `method_owners` /
//! `method_index`, args empty, or no resolvable slot signature —
//! a generic base owner whose mono the checker never retargeted
//! falls back to the plain call lanes instead of panicking).

use crate::ast::{Expr, ExprId};
use crate::ssa::{BinOp as SsaBinOp, InstKind, Operand, Type};
use crate::ssa_lower::{LowerCtx, OBJ_VTABLE_OFF};

pub(crate) mod by_name;
mod devirt;
mod slot_head;
pub(crate) mod widened;

pub(crate) use by_name::{applies as by_name_applies, emit as by_name_emit};
use devirt::devirt_target;
pub(crate) use devirt::overridden_below;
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
    let method_name = callee_name.strip_prefix("__dispatch_")?;
    // an any-widen retarget whose receiver runs one body splits as a direct call
    let wide = widened::plan(ctx, eid, args[0], method_name);
    if let Some(widened::Wide::One(_)) = wide {
        return None;
    }
    let owners = ctx.ast.method_owners.get(method_name).cloned()?;
    let method_idx = ctx.ast.method_index.get(method_name).copied()?;
    if args.is_empty() {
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
    // Devirtualization fast path — the receiver's STATIC class with
    // no method-declaring descendant makes the slot invariant across
    // every possible dynamic type (closed world: `method_owners`
    // lists every declarer), so the call goes direct — no vtable
    // load, and the inliner may inline it. A declaring descendant keeps the
    // polymorphic CallIndirect below.
    let devirt = devirt_target(ctx, args[0], method_name, &suffix, &owners);
    // Both resolutions happen BEFORE lowering args — a `?` after
    // lowering would hand the fallback lane already-emitted effects.
    let (direct_fid, sig_id, ret_ty) = match devirt {
        Some(fid) => (
            Some(fid),
            ctx.fn_sig_ids.get(&fid).copied(),
            ctx.f_ret_type_hint(fid),
        ),
        None => {
            let base_bare = format!("__cm_{}__{method_name}", owners[0]);
            let base_fid = match ctx.fn_table.get(&base_bare) {
                Some(fid) => *fid,
                None => *ctx.fn_table.get(&format!("{base_bare}{suffix}"))?,
            };
            let sig = *ctx.fn_sig_ids.get(&base_fid)?;
            (None, Some(sig), ctx.f_ret_type_hint(base_fid))
        }
    };
    let by_clone = matches!(wide, Some(widened::Wide::ByName(_)));
    if by_clone || direct_fid.is_none() && by_name::applies(ctx, args[0], method_name, sig_id) {
        let ret_ty = (wide.as_ref()).map_or(ret_ty, |w| ctx.f_ret_type_hint(w.head()));
        let recv = ctx.lower_expr(args[0]);
        let site = (args[0], recv);
        // the any lane counts what it is handed: only the arguments the
        // source wrote, not the dispatch stub's padded defaults
        let written = crate::ast::source_argc(ctx.ast, eid, args);
        return Some(by_name::emit(
            ctx,
            site,
            method_name,
            &args[1..written],
            ret_ty,
        ));
    }
    // every body the slot resolves to is a user method
    let mut holds = crate::ssa_lower::call_hold::Holds::default();
    // the owned temps below release after the call; a throw in a later
    // argument or in the body reached drops them on the way out
    let mut arg_toks: Vec<usize> = Vec::new();
    let mut arg_ops: Vec<Operand> = Vec::with_capacity(args.len());
    let rows = wide.and_then(widened::Wide::into_rows);
    let param_sig = rows
        .as_ref()
        .map_or(sig_id, |r| ctx.fn_sig_ids.get(&r.head).copied());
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
    let coerce_owned = match sig_id {
        Some(_) => crate::ssa_lower_call_terminal_coerce::coerce_args_by_param_tys(
            ctx,
            param_tys.get(user_at..).unwrap_or(&[]),
            args.get(1..).unwrap_or(&[]),
            arg_ops.get_mut(1..).unwrap_or(&mut []),
        ),
        None => Vec::new(),
    };
    head.insert(&mut arg_ops);
    let slot = (direct_fid, method_idx, sig_id, ret_ty);
    let typed = move |ctx: &mut LowerCtx<'_>, argv| typed_call(ctx, slot, argv);
    let r = match &rows {
        Some(w) => widened::emit(ctx, eid, w, arg_ops, typed),
        None => typed(ctx, arg_ops),
    };
    // a throwing override reaches the caller's handler: the stub's name
    // is never may-throw (it only forwards), so the check keys on every
    // body the slot can resolve to at or below the static class
    if rows.is_some_and(|w| w.throws) || slot_may_throw(ctx, args[0], method_name, &suffix, &owners)
    {
        ctx.emit_throw_check(None);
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
    (fid, idx, sig, ret_ty): (
        Option<crate::ssa::FuncId>,
        u32,
        Option<crate::ssa::SigId>,
        Type,
    ),
    argv: Vec<Operand>,
) -> Operand {
    Operand::Value(match fid {
        Some(fid) => (ctx.f).append_inst(ctx.cur_block, InstKind::Call(fid, argv), ret_ty, None),
        None => emit_vtable_call(ctx, idx, sig.unwrap(), ret_ty, argv),
    })
}

/// True iff a body the slot may resolve to for this receiver is a
/// may-throw fn. With a `ClassRef` receiver only the declarers at or
/// below its class count, and, when it declares none, the one it
/// inherits the method from; otherwise every owner does.
pub(crate) fn slot_may_throw(
    ctx: &LowerCtx<'_>,
    recv: ExprId,
    method_name: &str,
    suffix: &str,
    owners: &[String],
) -> bool {
    let static_class = match ctx.expr_types.get(&recv) {
        Some(crate::check::Type::ClassRef(key)) => {
            Some(key.split('<').next().unwrap_or(key.as_str()).to_string())
        }
        _ => None,
    };
    let inherited = static_class
        .as_deref()
        .filter(|c| !owners.iter().any(|o| o == c))
        .and_then(|c| inherited_from(ctx, c, owners));
    owners.iter().any(|o| {
        static_class.as_deref().is_none_or(|base| {
            crate::ast::method_owner_is_in_chain(&ctx.ast.class_parents, base, o)
                || inherited == Some(o.as_str())
        }) && [
            format!("__cm_{o}__{method_name}{suffix}"),
            format!("__cm_{o}__{method_name}"),
        ]
        .iter()
        .any(|n| ctx.may_throw_fns.contains(n))
    })
}

/// The nearest strict ancestor of `class` among `owners`: the body an
/// instance of `class` runs when `class` does not declare the method.
fn inherited_from<'a>(ctx: &LowerCtx<'_>, class: &str, owners: &'a [String]) -> Option<&'a str> {
    let mut cur = ctx.ast.class_parents.get(class).cloned().flatten();
    while let Some(c) = cur {
        if let Some(o) = owners.iter().find(|o| **o == c) {
            return Some(o.as_str());
        }
        cur = ctx.ast.class_parents.get(&c).cloned().flatten();
    }
    None
}

/// The slot call itself: load the receiver's vtable, load the
/// relative slot, add the table base back, `CallIndirect`. `argv[0]`
/// is the receiver. Shared with the sibling-dispatch lane, whose
/// Member-shape sites reach the same slot when the static class has
/// an overriding descendant.
pub(crate) fn emit_vtable_call(
    ctx: &mut LowerCtx<'_>,
    method_idx: u32,
    sig_id: crate::ssa::SigId,
    ret_ty: Type,
    argv: Vec<Operand>,
) -> crate::ssa::ValueId {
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
    ctx.f.append_inst(
        cur_block,
        InstKind::CallIndirect(sig_id, Operand::Value(fn_ptr), argv),
        ret_ty,
        None,
    )
}
