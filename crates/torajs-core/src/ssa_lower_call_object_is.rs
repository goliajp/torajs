//! `Object.is(a, b)` SameValue dispatch pulled out of
//! [`crate::ssa_lower::lower_expr_inner`] `Expr::Call` dispatch as
//! chunk-29 of the `Expr::Call` god-arm decomp (chunks 1-28 = ... +
//! Object.* integrity/meta cluster).
//!
//! v0.2 #3 — `Object.is(a, b)` per ES §20.1.2.9 SameValue. Dispatches
//! by arg SSA type:
//!
//!   - `Type::F64`         → `__torajs_object_is_f64`
//!     (NaN/NaN → `true`, +0/-0 → `false`; bit-level compare per spec)
//!   - `Type::Str` / `Substr` pair → the `===` string compare
//!   - `Type::I64` / `Bool` / heap pointer → `ICmp Eq` directly
//!     (same memory representation, so equality is identity)
//!
//! Mismatched-type args (e.g. `Object.is("1", 1)`) short-circuit to
//! `ConstBool(false)` since `===` says so.
//!
//! **Borrow detection (v0.4.0 fix)**: if an arg is an
//! `Ident` / `Member` / `Index` expression, the operand returned by
//! `lower_expr` is a **borrow** (the array / object slot still owns
//! the rc). Calling `emit_drop_value` on it would rc_dec the owner's
//! ref → eventually frees a still-live element → SIGSEGV on the next
//! access. So drop only fresh values (call results, literals, etc.).
//! Mirrors the borrow guard used by the console.log path below.
//! test262 staging/sm/Symbol/equality.js covered this — `Object.is`
//! on two indexed Symbol-array reads inside a loop crashed after the
//! first iter because the array's element rc was being dec'd by
//! `Object.is`.
//!
//! **Trailing args (S306)**: lower-and-drop `args[2..]` per S272 idiom
//! so step()-style side-effect exprs fire per ES §20.1.2.9 trailing-
//! arg ignore (check.rs S257 already typecheck-dropped).
//!
//! Returns `Some(op)` on hit; `None` on miss (non-Member callee,
//! non-`Object.is`, or `args.len() < 2`) so the caller falls through.

use crate::ast::{Expr, ExprId};
use crate::ssa::{IPred, InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    callee: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    let Expr::Member {
        obj: ns_id,
        name: m_name,
    } = ctx.ast.get_expr(callee)
    else {
        return None;
    };
    let recv_id = *ns_id;
    if m_name != "is" {
        return None;
    }
    let Expr::Ident(ns) = ctx.ast.get_expr(recv_id) else {
        return None;
    };
    if ns != "Object" {
        return None;
    }
    // S257 — widen `== 2` → `>= 2` per ES §20.1.2.9 trailing-arg
    // ignore. Lower args[0..2]; trailing dropped at lower-time.
    if args.is_empty() {
        // SameValue(undefined, undefined).
        return Some(Operand::ConstBool(true));
    }
    if args.len() == 1 {
        return Some(lower_single_arg(ctx, args[0]));
    }

    let a_borrow = matches!(
        ctx.ast.get_expr(args[0]),
        Expr::Ident(_) | Expr::UndefSlot(_) | Expr::Member { .. } | Expr::Index { .. }
    ) || ctx.is_held_regex_lit(args[0]);
    let b_borrow = matches!(
        ctx.ast.get_expr(args[1]),
        Expr::Ident(_) | Expr::UndefSlot(_) | Expr::Member { .. } | Expr::Index { .. }
    ) || ctx.is_held_regex_lit(args[1]);
    let a_op = ctx.lower_expr(args[0]);
    let b_op = ctx.lower_expr(args[1]);
    for &a in args.iter().skip(2) {
        let _ = ctx.lower_expr(a);
    }
    let a_ty = ctx.operand_ty(&a_op);
    let b_ty = ctx.operand_ty(&b_op);
    // An `any` slot is a REPRESENTATION, not a JS type — the same
    // sentence the I64/F64 arm below already makes about the numeric
    // split. Read as a type it made every mixed-lane pair unequal:
    // `Object.is(5 as any, 5)` was false, and so were the String, the
    // NaN and the object-identity spellings of the same question. Box
    // the concrete side and ask §7.2.11 SameValue, the kernel the
    // §10.1.6.3 redefine gate has used since it landed. It also
    // covers the Any/Any pair, which used to take the identity
    // compare below and could not see that an int32 5 and a double 5
    // are the same JS number.
    //
    // A `Ptr` operand joins them for the reason this rotation keeps
    // meeting: `null` and `undefined` are the SAME operand shape, so
    // the identity compare below answered `Object.is(null, undefined)
    // === true`. `box_to_any_from_expr` reads the checker's record of
    // which one it was and tags ANY_NULL vs ANY_UNDEF, and the kernel
    // tells them apart from there.
    let nullish_pair = matches!(a_ty, Type::Ptr) || matches!(b_ty, Type::Ptr);
    if a_ty == Type::Any || b_ty == Type::Any || nullish_pair {
        // the kernel only reads its operands
        let a_any = (a_ty != Type::Any).then(|| ctx.box_for_read(args[0], a_op));
        let b_any = (b_ty != Type::Any).then(|| ctx.box_for_read(args[1], b_op));
        let a_arg = a_any.as_ref().map_or(a_op, |b| b.op);
        let b_arg = b_any.as_ref().map_or(b_op, |b| b.op);
        let cur_block = ctx.cur_block;
        let r = ctx.f.append_inst(
            cur_block,
            InstKind::call(ctx.intrinsics.object_is_any, vec![a_arg, b_arg]),
            Type::Bool,
            None,
        );
        for b in [b_any, a_any].into_iter().flatten() {
            ctx.release_read_box(b);
        }
        drop_fresh(ctx, [(a_op, a_ty, a_borrow), (b_op, b_ty, b_borrow)]);
        return Some(Operand::Value(r));
    }
    // A view and a flat string are one JS type, and two views are not
    // the same cell when their text is the same: SameValue on two
    // strings is the content compare `===` makes.
    let stringish = |t: Type| matches!(t, Type::Str | Type::Substr);
    if stringish(a_ty) && stringish(b_ty) {
        let r =
            crate::ssa_lower_binop_inner_str_cmp::try_lower(ctx, crate::ast::BinOp::Eq, a_op, b_op)
                .expect("a string pair takes the string compare");
        drop_fresh(ctx, [(a_op, a_ty, a_borrow), (b_op, b_ty, b_borrow)]);
        return Some(r);
    }
    if a_ty != b_ty {
        // JS Number is ONE type — the I64/F64 split is a torajs
        // internal representation detail, so a numeric cross-tag
        // pair compares by value through the f64 SameValue kernel
        // (an i64-held value is always f64-exact under JS Number
        // semantics; the SiToFp widen is lossless there).
        if matches!(
            (a_ty, b_ty),
            (Type::I64, Type::F64) | (Type::F64, Type::I64)
        ) {
            let cur_block = ctx.cur_block;
            let widen = |ctx: &mut LowerCtx<'_>, op: Operand, ty: Type| -> Operand {
                if ty == Type::I64 {
                    Operand::Value(ctx.f.append_inst(
                        cur_block,
                        InstKind::SiToFp(op),
                        Type::F64,
                        None,
                    ))
                } else {
                    op
                }
            };
            let a_f = widen(ctx, a_op, a_ty);
            let b_f = widen(ctx, b_op, b_ty);
            let r = ctx.f.append_inst(
                cur_block,
                InstKind::call(ctx.intrinsics.object_is_f64, vec![a_f, b_f]),
                Type::Bool,
                None,
            );
            return Some(Operand::Value(r));
        }
        // === yields false on differing types; same for Object.is.
        // Drop only fresh args; borrows stay owned by their source.
        drop_fresh(ctx, [(a_op, a_ty, a_borrow), (b_op, b_ty, b_borrow)]);
        return Some(Operand::ConstBool(false));
    }

    let cur_block = ctx.cur_block;
    // Either F64 side may be a slot the sentinel analysis armed, and
    // SameValue makes undefined equal only to itself (§7.2.10 → the
    // SameValueNonNumber of §7.2.16). The kernel only ever sees
    // bits, and the sentinel rides a quiet NaN — SameValue(NaN, NaN)
    // is true, so `Object.is(u, NaN)` answered true where the spec
    // wants false. Only the undefined half is shared with strict
    // equality; the kernel keeps deciding the numbers.
    let a_armed =
        a_ty == Type::F64 && crate::ssa_lower_undef_f64_source::is_undef_f64_source(ctx, args[0]);
    let b_armed =
        a_ty == Type::F64 && crate::ssa_lower_undef_f64_source::is_undef_f64_source(ctx, args[1]);
    let result_v = match a_ty {
        Type::F64 => {
            let plain = ctx.f.append_inst(
                cur_block,
                InstKind::call(ctx.intrinsics.object_is_f64, vec![a_op, b_op]),
                Type::Bool,
                None,
            );
            if a_armed || b_armed {
                let folded = crate::ssa_lower_binop_f64_sentinel_eq::eq_with_sentinel(
                    ctx,
                    Operand::Value(plain),
                    a_op,
                    b_op,
                    a_armed,
                    b_armed,
                );
                match folded {
                    Operand::Value(v) => v,
                    _ => plain,
                }
            } else {
                plain
            }
        }
        _ => ctx.f.append_inst(
            cur_block,
            InstKind::ICmp(IPred::Eq, a_op, b_op),
            Type::Bool,
            None,
        ),
    };
    drop_fresh(ctx, [(a_op, a_ty, a_borrow), (b_op, b_ty, b_borrow)]);
    Some(Operand::Value(result_v))
}

/// Release the operands that are fresh values; a borrow stays its
/// source's.
fn drop_fresh(ctx: &mut LowerCtx<'_>, ops: [(Operand, Type, bool); 2]) {
    for (op, ty, borrow) in ops {
        if !borrow {
            ctx.emit_drop_value(op, ty);
        }
    }
}

/// `Object.is(x)` — §20.1.2.9 with the missing second argument read
/// as `undefined`: SameValue(x, undefined).
fn lower_single_arg(ctx: &mut LowerCtx<'_>, arg: ExprId) -> Operand {
    // §20.1.2.9 — the missing second argument is `undefined`:
    // `Object.is(null)` is false, `Object.is(undefined)` true
    // (test262 not-same-value-x-y-null and siblings). The one
    // written argument boxes and asks the SameValue kernel
    // against the undefined box; a `Ptr` operand boxes like the
    // nullish pair below.
    let a_borrow = matches!(
        ctx.ast.get_expr(arg),
        Expr::Ident(_) | Expr::UndefSlot(_) | Expr::Member { .. } | Expr::Index { .. }
    ) || ctx.is_held_regex_lit(arg);
    let a_op = ctx.lower_expr(arg);
    let a_ty = ctx.operand_ty(&a_op);
    // the kernel only reads its operand
    let a_read = (a_ty != Type::Any).then(|| ctx.box_for_read(arg, a_op));
    let a_any = a_read.as_ref().map_or(a_op, |b| b.op);
    let cur_block = ctx.cur_block;
    let undef = ctx.f.append_inst(
        cur_block,
        InstKind::BoxAny(5, Operand::ConstI64(0)),
        Type::Any,
        None,
    );
    let r = ctx.f.append_inst(
        cur_block,
        InstKind::call(
            ctx.intrinsics.object_is_any,
            vec![a_any, Operand::Value(undef)],
        ),
        Type::Bool,
        None,
    );
    if let Some(b) = a_read {
        ctx.release_read_box(b);
    }
    if !a_borrow {
        ctx.emit_drop_value(a_op, a_ty);
    }
    Operand::Value(r)
}
