//! `JSON.stringify(value, replacer?, space?)` — recursive type-aware
//! serializer trampoline pulled out of
//! [`crate::ssa_lower::lower_expr_inner`]'s `Expr::Call` god-arm as
//! chunk-55 of the decomp (chunks 1-54 = ... + dead JSON.stringify
//! 1-arg arm removal).
//!
//! Each call site is monomorphized inline by the receiver method
//! `lower_json_stringify` based on the static SSA type of `value`:
//! primitives → direct formatter, strings → quote helper, arrays /
//! structs → loop / static unfold + `__torajs_str_concat` chain.
//! No collector involvement, single linear pass.
//!
//! - **S311** — `replacer` (args[1]) and `space` (args[2]) are
//!   evaluated left-to-right per ES §25.5.2 even when they turn out
//!   to be inert, so the loop below lowers every trailing argument
//!   for its side effects. A `space` becomes a gap Str the static
//!   unfold splices; a callable (or `any`) `replacer` takes the call
//!   OUT of the static unfold entirely — see `serves_as_replacer`.
//!
//! Returns `Some(op)` on hit; `None` on miss (callee not the
//! `JSON.stringify` Member-Ident shape, or args empty — the
//! typechecker upstream rejects the 0-arg form so the empty-args
//! guard is defensive).

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

mod nullish;

pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    callee: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    if args.is_empty() {
        return None;
    }
    let Expr::Member {
        obj: ns_id,
        name: m_name,
    } = ctx.ast.get_expr(callee)
    else {
        return None;
    };
    if m_name != "stringify" {
        return None;
    }
    let ns_id = *ns_id;
    let Expr::Ident(ns) = ctx.ast.get_expr(ns_id) else {
        return None;
    };
    if ns != "JSON" {
        return None;
    }
    let arg_op = crate::ssa_lower_iface::lower_reflect_arg(ctx, args[0]);
    // Rotation 543 — both walks below READ the value they serialize;
    // neither consumes it. Only the step-12 sentinel arm released its
    // argument temp, so `JSON.stringify({a: 1})` (14.57 MB over 200k
    // churn) and `JSON.stringify([1, 2])` (27.20 MB) had no release
    // site, against 1.72 MB for the same loop over a bound receiver.
    // A number / string argument self-gates out (Copy, and a string
    // literal is not an owned shape), which is why only the composite
    // spellings leaked.
    let arg_raw = arg_op;
    let arg_ty = ctx.operand_ty(&arg_op);
    // The checker's type for the argument rides along: SSA folds
    // `undefined` and `null` into one pointer-shaped slot, while
    // §25.5.2.4 omits an undefined property and prints a null one.
    // The walk peels this in step with its own shape recursion.
    let arg_fe = ctx.expr_types.get(&args[0]).cloned();
    let mut space_op = None;
    let mut replacer_op = None;
    // Rotation 543 — slots 1 and 2 are read the same way slot 0 is:
    // the box is rc-neutral and the kernel only borrows. Keep the
    // PRE-box operand and its ExprId so the release sees the
    // replacer's own `Type::Closure` — a per-call arrow mints a fresh
    // env block, which `release_owned_temp` recognises only through
    // `expr_minted_closure`, i.e. only before the any box.
    let mut replacer_raw: Option<(ExprId, Operand)> = None;
    let mut space_raw: Option<(ExprId, Operand)> = None;
    for (n, &a) in args.iter().enumerate().skip(1) {
        let op = ctx.lower_expr(a);
        if n == 1 && serves_as_replacer(ctx, a) {
            replacer_raw = Some((a, op));
            replacer_op = Some(ctx.box_to_any_from_expr(a, op));
        }
        if n == 2 {
            let ty = ctx.operand_ty(&op);
            // A pointer-shaped `space` is the `null` / `undefined`
            // spelling of "no indent" — step 8 leaves the gap empty,
            // so the static lane already answers byte-identically.
            if !matches!(ty, Type::Ptr) {
                space_raw = Some((a, op));
                space_op = Some((op, ty));
            }
        }
    }
    // The static unfold keeps its own frontend types, so it takes
    // the gap as a Str it splices into its concat chain. Computing it
    // is a single call at the call site, and every indent emission
    // downstream is behind `Option::is_some` — the compact form's
    // instruction sequence is untouched.
    // only an object `space` can run user code (a primitive gap is a
    // pure normalization), so a number or string keeps its sequence
    let gap_may_throw = space_op
        .as_ref()
        .is_some_and(|(_, t)| !matches!(t, Type::F64 | Type::I64 | Type::Str | Type::Bool));
    let gap = space_op.map(|(space, space_ty)| {
        // the kernel only reads the box: a view's is released after it
        let read = (!matches!(space_ty, Type::Any)).then(|| ctx.box_op_for_read(space));
        let g = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::Call(
                ctx.intrinsics.anyv_json_gap_str,
                vec![read.as_ref().map_or(space, |b| b.op)],
            ),
            Type::Str,
            None,
        );
        if let Some(b) = read {
            ctx.release_read_box(b);
        }
        Operand::Value(g)
    });
    if gap_may_throw && let Some(g) = gap {
        gap_throw_check(ctx, (args[0], &arg_raw), [&replacer_raw, &space_raw], g);
    }
    // slots 1 and 2 stay live until their release after the walk, so
    // every throw edge of the walk releases them as well
    let extra_parked = park_extra_args(ctx, [&replacer_raw, &space_raw]);
    // A replacer can substitute ANY node's value at run time, so the
    // shape the static unfold monomorphizes against stops being known
    // — the whole walk moves into the kernel, with the value boxed
    // into the any lane the kernel serializes.
    if let Some(rep) = replacer_op {
        // the kernel only reads the value's box: a view's is released after it
        let read = ctx.box_for_read(args[0], arg_op);
        let gap_arg = gap.unwrap_or(Operand::ConstPtrNull);
        let out = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::Call(
                ctx.intrinsics.json_stringify_full,
                vec![read.op, rep, gap_arg, Operand::ConstI64(0)],
            ),
            Type::Str,
            None,
        );
        if let Some(g) = gap {
            ctx.emit_drop_value(g, Type::Str);
        }
        ctx.release_read_box(read);
        ctx.emit_throw_check_releasing(args[0], &arg_raw);
        unpark_extra_args(ctx, extra_parked);
        release_extra_args(ctx, &replacer_raw, &space_raw);
        return Some(Operand::Value(out));
    }
    // §25.5.2 step 12 — a top-level `undefined` or callable
    // serializes to NOTHING, so the CALL answers the undefined value
    // rather than any text. SSA folds `undefined` into the same Ptr
    // slot as `null`, which does print "null", so the verdict rides
    // down from the checker's type the way the composite arms take
    // it; a Closure has no static walk at all and used to be a loud
    // reject. Deliberately AFTER the replacer branch: with a function
    // replacer the root is still offered to it and can come back as
    // anything (`JSON.stringify(undefined, () => 42)` is "42").
    if (matches!(arg_fe, Some(crate::check::Type::Undefined))
        || matches!(arg_ty, Type::Closure(_) | Type::FnSig(_)))
        && let Some(sentinel) = ctx.str_undef_sentinel_for(Type::Str)
    {
        ctx.release_owned_temp(args[0], &arg_op);
        unpark_extra_args(ctx, extra_parked);
        release_extra_args(ctx, &replacer_raw, &space_raw);
        if let Some(g) = gap {
            ctx.emit_drop_value(g, Type::Str);
        }
        return Some(sentinel);
    }
    // the gap is held across the walk the same way; the object-space
    // check above already released it on its own throw edge
    let gap_parked = gap.map(|g| ctx.push_throw_temp(g, Type::Str));
    let out = nullish::lower_arg(ctx, args[0], arg_op, arg_ty, arg_fe, gap);
    if let Some(tok) = gap_parked {
        ctx.pop_throw_temp(tok);
    }
    if let Some(g) = gap {
        ctx.emit_drop_value(g, Type::Str);
    }
    ctx.release_owned_temp(args[0], &arg_raw);
    unpark_extra_args(ctx, extra_parked);
    release_extra_args(ctx, &replacer_raw, &space_raw);
    Some(out)
}

/// Settle the owned temps handed to slots 1 and 2. A per-call arrow
/// replacer (`JSON.stringify(o, (k, v) => v)`) mints a fresh closure
/// env every iteration and was the last leak left in this lane: 200k
/// churn at 14.78 MB RSS against 1.93 MB with the same arrow hoisted
/// into a binding.
/// §25.5.2.1 step 5 converts a Number or String object `space`
/// before anything is serialized; a user `valueOf` / `toString` that
/// throws ends the call there. The kernel answers an empty gap with
/// the throw pending, which the throw edge drops with the argument
/// temps still held.
fn gap_throw_check(
    ctx: &mut LowerCtx<'_>,
    (arg, arg_raw): (ExprId, &Operand),
    extra: [&Option<(ExprId, Operand)>; 2],
    gap: Operand,
) {
    let mut parked = vec![ctx.park_owned_temp(arg, arg_raw)];
    for (eid, op) in extra.into_iter().flatten() {
        parked.push(ctx.park_owned_temp(*eid, op));
    }
    ctx.emit_throw_check_owned(None, gap, Type::Str);
    for tok in parked.into_iter().rev() {
        ctx.unpark_owned_temp(tok);
    }
}

fn park_extra_args(
    ctx: &mut LowerCtx<'_>,
    extra: [&Option<(ExprId, Operand)>; 2],
) -> [Option<usize>; 2] {
    extra.map(|e| {
        e.as_ref()
            .and_then(|(eid, op)| ctx.park_owned_temp(*eid, op))
    })
}

fn unpark_extra_args(ctx: &mut LowerCtx<'_>, parked: [Option<usize>; 2]) {
    for tok in parked {
        ctx.unpark_owned_temp(tok);
    }
}

fn release_extra_args(
    ctx: &mut LowerCtx<'_>,
    replacer_raw: &Option<(ExprId, Operand)>,
    space_raw: &Option<(ExprId, Operand)>,
) {
    for (eid, op) in [replacer_raw, space_raw].into_iter().flatten() {
        ctx.release_owned_temp(*eid, op);
    }
}

/// `true` when slot 2's checked type is one §25.5.2 step 4 would
/// actually consult — a callable (step 4.a), an array (step 4.b's
/// PropertyList), or an `Any` whose run-time shape only the kernel
/// can test. Everything else (a string, a number, `null`,
/// `undefined`) the spec discards outright, so the static unfold
/// keeps serving it and its instruction sequence is untouched.
fn serves_as_replacer(ctx: &LowerCtx<'_>, a: ExprId) -> bool {
    matches!(
        ctx.expr_types.get(&a),
        Some(
            crate::check::Type::Function(_, _)
                | crate::check::Type::Array(_)
                | crate::check::Type::Any
        )
    )
}
