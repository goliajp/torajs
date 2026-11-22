//! `Expr::BinOp { op, left, right }` lowering pulled out of
//! [`crate::ssa_lower::lower_expr_inner`]'s `Expr::BinOp` match arm
//! as chunk-81 of the decomp.
//!
//! Dispatch ladder:
//!
//! 1. **Short-circuit logical** (`&&` / `||`) — route to
//!    `lower_logical_and` / `lower_logical_or` BEFORE eager binop
//!    lowering (control flow vs. eager evaluation).
//! 2. **AST-level fold** for `Eq` / `Neq`:
//!    - V3-18 Phase D — `undefined === null` / `=== undefined` /
//!      `null === null` etc. compile-time fold (both lower to
//!      `ConstPtrNull` at runtime layer but JS spec distinguishes
//!      them).
//!    - V3-18 m2.e — `<prim>.constructor === <Ctor>` fold via
//!      `try_fold_constructor_eq`.
//!    - Perf fast-path — `s === "literal"` (short literal ≤16 bytes)
//!      via `try_inline_str_eq_with_literal` (skips `__torajs_str_eq`
//!      runtime call, which cannot be inlined across the staticlib).
//! 3. **Eager evaluation + `lower_binop_with_ids`** (passes operand
//!    ExprIds so Eq/Neq Any-side packing picks `ANY_UNDEF=5` vs
//!    `ANY_NULL=0` correctly).
//! 4. **Refcount drop dance** — TS-shape: `a + b` (string concat)
//!    does NOT consume operands; concat runtime allocs fresh without
//!    freeing inputs. Drop refcounted fresh-owned operands left over
//!    from BinOp on Str / Substr (Eq / Neq / Add). `Ident` / `Member`
//!    / `Index` source means we don't own the heap.
//! 5. **bigint throw-check** — `P7.4-a-b`: a bigint Div/Mod/Pow/Shl/
//!    Shr helper may have called `__torajs_throw_range_error`. Emit
//!    `emit_throw_check(None)` AFTER operands are dropped (block
//!    split before drops would strand the refcounted a/b).

use crate::ast::{BinOp as AstBinOp, Expr, ExprId};
use crate::ssa::Operand;
use crate::ssa_lower::LowerCtx;

mod square;
pub(crate) mod str_check;
pub(crate) mod trunc;

pub(crate) fn lower(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    op: AstBinOp,
    left: ExprId,
    right: ExprId,
) -> Operand {
    let str_deferred = str_check::take_root(ctx, eid);
    // Band B first: the checker already decided this pair can only
    // throw (`Ast::spec_throws`), so there is nothing for the operator
    // lanes below to dispatch on. See `ssa_lower_spec_throw`.
    if let Some(v) = crate::ssa_lower_spec_throw::try_emit(ctx, eid, &[left, right]) {
        return v;
    }
    if let Some(v) =
        crate::ssa_lower_stmt_for_of_split_iter::part_concat::try_lower(ctx, op, left, right)
    {
        ctx.binop.str_check.emitted = true;
        str_check::finish(ctx, str_deferred, v);
        return v;
    }
    // M1.5 — short-circuit `&&` / `||` need control flow, not eager
    // evaluation. Route through their own lowering before calling
    // lower_binop (which assumes both operands are already lowered).
    if matches!(op, AstBinOp::LAnd) {
        return ctx.lower_logical_and(eid, left, right);
    }
    if matches!(op, AstBinOp::LOr) {
        return ctx.lower_logical_or(eid, left, right);
    }
    if matches!(op, AstBinOp::Eq | AstBinOp::Neq) {
        if let Some(r) = try_fold_undef_null_eq(ctx, op, left, right) {
            return r;
        }
        // V3-18 m2.e — `<prim>.constructor === <Ctor>` /
        // `<Ctor> === <prim>.constructor` compile-time fold.
        if let Some(r) = ctx.try_fold_constructor_eq(op, left, right) {
            return r;
        }
        // Perf fast-path — `s === "literal"` / `s !== "literal"`
        // (short literal ≤16 bytes) inline len-eq + byte-eq chain,
        // skipping `__torajs_str_eq` runtime call (it cannot be inlined
        // across the staticlib). Critical for switch-on-string hot loops.
        if let Some(r) = ctx.try_inline_str_eq_with_literal(op, left, right) {
            return r;
        }
    }
    // RFC 20260719-fn-tostring-source B6 — `"" + Math.max`: a
    // namespace-static builtin fn member has no value form to lower;
    // in the Add-concat face fold that side to the JSC named native
    // form (§13.15.3 ToPrimitive on a fn is its toString), mirroring
    // the `.toString()` / `String()` folds. Non-Add ops fall through
    // to the operand lower's loud reject.
    let lower_operand = |ctx: &mut LowerCtx<'_>, eid: ExprId| {
        if matches!(op, AstBinOp::Add)
            && let Some(text) =
                crate::ssa_lower_call_fn_tostring::namespace_static_native_form(ctx, eid)
        {
            let s = ctx.intern_string_literal(&text);
            return Operand::Value(s);
        }
        ctx.lower_expr(eid)
    };
    let mut sq = square::SquareCmp::begin(ctx, eid, op, left, right);
    // a truncated operand of `+ - * %` hands the truncation to its own
    // operands; see `trunc`
    let trunc = trunc::consumed(ctx, eid);
    let mark = trunc::truncates(op) || (trunc && trunc::passes(op));
    let a = trunc::operand(ctx, mark, left, |ctx| {
        sq.operand(ctx, true, left, |ctx| lower_operand(ctx, left))
    });
    // Rotation 550 — a fresh-owned left operand is live across the
    // right operand's lower and the kernel (any_add's ToPrimitive
    // walk, the bigint helpers, an Any→number coerce all have throw
    // edges); park both operands on `temps.throw_live` until the
    // post-kernel drops below take over. Pre-550 `mk(i) + boom()`
    // stranded the object per caught throw (40MB / 600k against a
    // 2MB flat band; `s(i) + boom()` 21MB) — and a template literal
    // is this chain (`String(a) + "b" + String(boom())`).
    let a_ty = ctx.operand_ty(&a);
    let a_owned = a_ty.is_refcounted() && ctx.expr_is_fresh_owned(left);
    let a_tok = a_owned.then(|| ctx.push_throw_temp(a, a_ty));
    let b = trunc::operand(ctx, mark, right, |ctx| {
        sq.operand(ctx, false, right, |ctx| lower_operand(ctx, right))
    });
    let b_ty = ctx.operand_ty(&b);
    let b_owned = b_ty.is_refcounted() && ctx.expr_is_fresh_owned(right);
    let b_tok = b_owned.then(|| ctx.push_throw_temp(b, b_ty));
    // TS-shape: `a + b` (string concat) does NOT consume the
    // operands — both `a` and `b` keep their heaps and remain
    // readable + droppable afterwards. The concat runtime produces
    // a fresh allocation without freeing inputs.
    let unbounded = matches!(op, AstBinOp::Add | AstBinOp::Sub | AstBinOp::Mul)
        && !ctx.num_f64_slots.arith_in_window(eid);
    let saved_unbounded = std::mem::replace(&mut ctx.binop.arith_unbounded, unbounded);
    let saved_trunc = std::mem::replace(&mut ctx.binop.trunc_consumed, trunc);
    let result = sq.lower(ctx, op, (a, b), (left, right));
    ctx.binop.trunc_consumed = saved_trunc;
    ctx.binop.arith_unbounded = saved_unbounded;
    ctx.unpark_owned_temp(b_tok);
    ctx.unpark_owned_temp(a_tok);
    // Drop fresh-owned refcounted operands left over from BinOp on
    // Str / Substr (Eq / Neq / Add). lower_binop doesn't consume —
    // every concat / str_eq path keeps the inputs live. If the
    // source-level expr was an `Ident` / `Member` / `Index` we don't
    // own the heap (the binding does), so leave it alone. Anything
    // else (`String` literal, `Call` returning Str, sub-BinOp concat
    // result, etc.) was a fresh alloc whose ownership ends here.
    if a_owned {
        ctx.emit_drop_value(a, a_ty);
    }
    if b_owned {
        ctx.emit_drop_value(b, b_ty);
    }
    // P7.4-a-b — a bigint Div/Mod/Pow/Shl/Shr helper may have called
    // __torajs_throw_range_error. Emit the throw-check AFTER the
    // operands are dropped (a block split before the drops would
    // strand the refcounted a/b). Last action on the normal path;
    // #13's binding-slot entry-hoist keeps a `let c = …` slot in
    // the entry block so the post-split scope-end drop's load still
    // resolves.
    if std::mem::take(&mut ctx.bigint_op_may_throw) {
        ctx.emit_throw_check(None);
    }
    str_check::finish(ctx, str_deferred, result);
    result
}

fn try_fold_undef_null_eq(
    ctx: &LowerCtx<'_>,
    op: AstBinOp,
    left: ExprId,
    right: ExprId,
) -> Option<Operand> {
    // V3-18 Phase D — `undefined === null` and friends. Both lower
    // to ConstPtrNull at the runtime layer (no Type::Undefined
    // sentinel yet), but JS spec distinguishes them. Pattern-match
    // the Ident form and fold at AST level: undefined === null →
    // false, undefined === undefined → true, etc.
    let l_is_undef = matches!(ctx.ast.get_expr(left), Expr::Ident(n) if n == "undefined");
    let l_is_null = matches!(ctx.ast.get_expr(left), Expr::Null);
    let r_is_undef = matches!(ctx.ast.get_expr(right), Expr::Ident(n) if n == "undefined");
    let r_is_null = matches!(ctx.ast.get_expr(right), Expr::Null);
    if (l_is_undef || l_is_null) && (r_is_undef || r_is_null) {
        let same = (l_is_undef && r_is_undef) || (l_is_null && r_is_null);
        let result = if matches!(op, AstBinOp::Eq) {
            same
        } else {
            !same
        };
        return Some(Operand::ConstBool(result));
    }
    None
}
