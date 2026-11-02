//! The two throwing write lanes of [`super`] — a write to an
//! unresolvable name in strict code (§6.2.5.6) and a write to an
//! immutable binding (§15.5.5 a fn-expression's own self-name,
//! §9.1.1.1.5 a `const`). Split out at the 500-line limit (rotation
//! 635); a child module reaches the parent's private items directly,
//! so nothing changed visibility.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand};
use crate::ssa_lower::LowerCtx;

/// RFC 20260730-undeclared-ident, write position — §6.2.5.6 PutValue
/// on an unresolvable Reference (the checker marked the target eid).
/// The RHS lowers first (§13.15.2 rref before PutValue) and its value
/// drops — the throw makes it unobservable — then the ReferenceError
/// raiser fires with the same `<name> is not defined` kernel the read
/// side uses. The lane past the throw-check is unreachable;
/// `undefined`'s shape stands in so the enclosing expression still
/// types out.
/// A write that lands on an immutable binding, whichever kind — the
/// caller has already decided that, because the two kinds differ in
/// WHEN they throw, not in what they throw: a fn-expression self-name
/// is created with S = false and a sloppy write to it is a silent
/// no-op, while a `const` is a strict binding and throws either way.
///
/// §13.15.2 — the RHS evaluates first and its value drops (the throw
/// makes it unobservable), then the readonly-assign raiser records the
/// pending TypeError and the throw-check propagates it. `undefined`'s
/// shape stands in so the enclosing expression still types out.
pub(super) fn lower_immutable_write_throw(ctx: &mut LowerCtx<'_>, value: ExprId) -> Operand {
    lower_and_discard_rhs(ctx, value);
    let raiser = ctx.intrinsics.throw_readonly_assign;
    let cur_block = ctx.cur_block;
    ctx.f.append_void(cur_block, InstKind::Call(raiser, vec![]));
    ctx.emit_throw_check(None);
    Operand::ConstPtrNull
}

pub(super) fn lower_undeclared_write_throw(
    ctx: &mut LowerCtx<'_>,
    name: &str,
    value: ExprId,
    dead_zone: bool,
) -> Operand {
    lower_and_discard_rhs(ctx, value);
    let name_str = ctx.intern_string_literal(name);
    // The rhs is evaluated either way (§13.15.2 evaluates it before
    // PutValue), so only the raiser differs.
    let raiser = if dead_zone {
        ctx.intrinsics.throw_reference_error_tdz
    } else {
        ctx.intrinsics.throw_reference_error_name
    };
    let cur_block = ctx.cur_block;
    ctx.f.append_void(
        cur_block,
        InstKind::Call(raiser, vec![Operand::Value(name_str)]),
    );
    ctx.emit_throw_check(None);
    Operand::ConstPtrNull
}

/// §13.15.2 evaluates the rhs before PutValue, and the throw makes its
/// value unobservable — so it is released here only when THIS site
/// owns it. A borrow (a local's load, a param) belongs to its binding,
/// which drops it on the way out: releasing it here as well freed the
/// block once too often (rotation 652: `function w() { zzz = arguments }`
/// — the materialized `arguments` array is a local — handed its block
/// to the pooled allocator, the ReferenceError message string took the
/// block, and the local's own drop then decremented the message's first
/// byte: `zzz is not defined` read back as `yzz is not defined`).
fn lower_and_discard_rhs(ctx: &mut LowerCtx<'_>, value: ExprId) {
    let v = ctx.lower_expr(value);
    crate::ssa_lower_assign::run_store_check(ctx, value, &v);
    let v_ty = ctx.operand_ty(&v);
    if !v_ty.is_copy() && ctx.expr_is_fresh_owned(value) {
        ctx.emit_drop_value(v, v_ty);
    }
}
