//! `<Str>.replace(pattern, cb)` / `replaceAll(pattern, cb)` — the
//! functional-replaceValue lane for STRING patterns (test262-bug-corpus
//! RC-4 replace A1_T4). Fires ahead of the generic str_str argv tower
//! in [`crate::ssa_lower_str_str_dispatch`]: that tower is
//! `(Str, Str, Str)`-shaped, and before this lane a closure
//! replacement was passed raw into `__torajs_str_replace`'s third Str
//! param — the runtime deref'd the closure block as a Str and
//! SIGSEGV'd.
//!
//! The runtime helper (`torajs-str/transform/replace_fn.rs`) invokes
//! the callback through the closure's boxed entry (+32), so any
//! callback param shape works (untyped params are Type::Any at the
//! ABI; extra declared params read the undefined argv pad). The
//! callback may throw — the call site propagates via
//! `emit_throw_check`.
//!
//! Gate is the CHECKER type of args[1] (`Type::Function`), not the
//! lowered operand type — deciding after `lower_expr` would double-
//! lower the arg on the fall-through path (double side effects +
//! a leaked minted env).

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// Try to lower `<Str>.{replace|replaceAll}(pattern, cb)`. Returns
/// `Some(result)` when args[1] is checker-typed as a function;
/// `None` falls through to the generic Str dispatch tower.
pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    method: &str,
    args: &[ExprId],
    recv_op: Operand,
) -> Option<Operand> {
    if !matches!(method, "replace" | "replaceAll") || args.len() < 2 {
        return None;
    }
    // Rotation 446 — an `any`-typed replaceValue makes §22.1.3.19
    // step 5's IsCallable a RUNTIME question (a fn-return face's
    // promoted value is exactly `any`); deciding it statically
    // spliced the function's source text into the output. Same
    // pattern gate as the functional lane below, one kernel that
    // branches on the cell tag.
    let repl_is_any = matches!(ctx.expr_types.get(&args[1]), Some(crate::check::Type::Any));
    if !repl_is_any
        && !matches!(
            ctx.expr_types.get(&args[1]),
            Some(crate::check::Type::Function(..))
        )
    {
        return None;
    }
    // Pattern gate decides on the CHECKER type before lowering (a
    // post-lower fall-through would double-lower args[0]). Null /
    // undefined literals fold to their ToString text (§22.1.3.18
    // step 3 — the test262 A1_T4 shape is `replace(null, fn)`);
    // other non-Str patterns (Any / number) stay on their existing
    // paths.
    let owned_base = ctx.temps.argv_owned.len();
    let pat = match ctx.expr_types.get(&args[0]) {
        Some(crate::check::Type::String) => {
            let p = ctx.lower_expr(args[0]);
            let p_ty = ctx.operand_ty(&p);
            // a substring view is read in place by the `_v` twins below
            if !matches!(p_ty, Type::Str | Type::Substr) {
                return None;
            }
            // a fresh pattern (`t.slice(1)`, a concat) is released after
            // the call, on its throw edge too
            if ctx.expr_is_fresh_owned(args[0]) {
                ctx.park_argv_owned(p, p_ty);
            }
            p
        }
        Some(crate::check::Type::Null) => Operand::Value(ctx.intern_string_literal("null")),
        Some(crate::check::Type::Undefined) => {
            Operand::Value(ctx.intern_string_literal("undefined"))
        }
        _ => return None,
    };
    if repl_is_any {
        let raw = ctx.lower_expr(args[1]);
        // the kernel only reads the box: a view's is released after it
        let repl_av = ctx.box_for_read(args[1], raw);
        for &a in args.iter().skip(2) {
            let _ = ctx.lower_expr(a);
        }
        let fid = if ctx.operand_ty(&pat) == Type::Substr {
            crate::ssa_lower_str_str_intrinsic::view_args::view_twins(ctx).replace_any_repl_v
        } else {
            ctx.intrinsics.str_replace_any_repl
        };
        let all = Operand::ConstI64(i64::from(method == "replaceAll"));
        let v = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::Call(fid, vec![recv_op, pat, repl_av.op, all]),
            Type::Str,
            None,
        );
        // ToString(replaceValue) may throw (a Symbol replacement),
        // and a functional replacement's callback may too.
        ctx.emit_throw_check(None);
        ctx.release_read_box(repl_av);
        crate::ssa_lower_str_str_intrinsic::drain_owned_temps(ctx, owned_base);
        return Some(Operand::Value(v));
    }
    let repl = ctx.lower_expr(args[1]);
    let repl_ty = ctx.operand_ty(&repl);
    if !matches!(repl_ty, Type::Closure(_)) {
        // A named global fn reaches here as Type::FnSig — it has no
        // env block and no boxed entry, so the runtime protocol
        // can't invoke it. Loud reject over silent-wrong.
        panic!(
            "ssa-lower: s.{method}(pat, fn) — fn replacement must be a closure \
             (arrow / function expression), got {repl_ty:?}"
        );
    }
    // ES §22.1.3.{18,19} silently ignore args past (pattern,
    // replacement) — lower trailing args for side effects (S321
    // mirror from the regex lane).
    for &a in args.iter().skip(2) {
        let _ = ctx.lower_expr(a);
    }
    let fid = if method == "replace" {
        ctx.intrinsics.str_replace_fn
    } else {
        ctx.intrinsics.str_replace_all_fn
    };
    let mut argv = vec![recv_op, pat, repl];
    let fid = crate::ssa_lower_str_str_intrinsic::view_args::twin(ctx, fid, &mut argv);
    let v = ctx
        .f
        .append_inst(ctx.cur_block, InstKind::Call(fid, argv), Type::Str, None);
    // The callback can throw — propagate the pending throw.
    ctx.emit_throw_check(None);
    // Release an inline closure literal's minted env after the
    // runtime call consumed it (RFC 20260705 chunk 552 mirror).
    ctx.release_owned_temp(args[1], &repl);
    crate::ssa_lower_str_str_intrinsic::drain_owned_temps(ctx, owned_base);
    Some(Operand::Value(v))
}
