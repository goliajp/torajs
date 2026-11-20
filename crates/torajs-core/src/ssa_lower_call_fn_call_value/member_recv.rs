//! The receiver an element- or member-held fn value gets from
//! `.call` / `.apply`.

use crate::ast::{Expr, ExprId};
use crate::ssa::Operand;
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_call_fn_indirect::rest_tail;

/// The receiver a MEMBER-held fn value gets from `.call` / `.apply`.
///
/// An ns-static cell must take the BOXED dual entry — its fn_addr is
/// the typed-slot boundary throw and the real dispatcher lives behind
/// `CLOSURE_BOXED_ENTRY_OFF` (the same lane `variadic_locals` routes
/// an alias call through). A non-callable repr answers `None` and
/// falls through to the `resolve_callee` panic exactly as before.
///
/// Dropping the thisArg was right while the answer here was always
/// the no-this subset, and stopped being right once a promoted
/// declaration's shim became reachable through a FIELD:
/// `const o = { m: t }; o.m.call(r, 1)` read `undefined` for `this`
/// where bun reads `r` — and so did the function-expression twin, so
/// this is the lane's own gap, not one the named-fn family brought.
/// The two arms above test the callee's SPELLING
/// (`fnexpr_recv_locals` / `fnexpr_recv_fns`) and a field read spells
/// neither; a runtime fact is what
/// [`crate::ssa_lower_call_recv_gate`] exists for, and
/// `RecvSeed::Boxed`'s own doc names this very thisArg. A cell that
/// is not promoted takes the gate's plain arm and ignores the seed,
/// so every shape that answered correctly before is byte-identical.
///
/// `box_to_any` is RC-neutral, so the thisArg's fresh ownership still
/// ends in this frame — after the call rather than before it.
pub(super) fn lower_member_receiver(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    obj: ExprId,
    this_eid: ExprId,
    rest: &[ExprId],
) -> Option<Operand> {
    let is_ns_static =
        crate::ssa_lower_stmt_let_decl_method_value::ns_static_member_init_id(ctx, obj).is_some();
    let callee_op = ctx.lower_expr(obj);
    let callee_ty = ctx.operand_ty(&callee_op);
    // §20.2.3.3 step 3 — the thisArg evaluates after the callee
    // reference, whichever arm below takes the call.
    let t_op = ctx.lower_expr(this_eid);
    let t_ty = ctx.operand_ty(&t_op);
    let t_fresh = t_ty.is_refcounted() && ctx.expr_is_fresh_owned(this_eid);
    let out = match callee_ty {
        // an element of the census takes the boxed entry, as a plain
        // call through it does, with the explicit receiver in place of
        // the array
        crate::ssa::Type::Closure(sig) if face_elem_read(ctx, obj) => {
            crate::ssa_lower_nullable_guard::emit_undefable_heap_guard(ctx, obj, &callee_op);
            let this = ctx.box_to_any_from_expr(this_eid, t_op);
            Some(crate::ssa_lower_call_closure_local::emit_face_slot_call(
                ctx,
                (eid, sig),
                callee_op,
                Some(this),
                rest,
            ))
        }
        crate::ssa::Type::Closure(sig) if rest_tail(ctx, obj) && !is_ns_static => {
            let this = ctx.box_to_any_from_expr(this_eid, t_op);
            let packed = crate::ssa_lower_any_method_call::pack_any_argv(ctx, rest);
            Some(
                crate::ssa_lower_call_closure_local::emit_variadic_call_conv(
                    ctx,
                    callee_op,
                    Some(this),
                    packed,
                    rest.len() as i64,
                    sig,
                ),
            )
        }
        crate::ssa::Type::Closure(sig) if is_ns_static => Some(
            crate::ssa_lower_call_closure_local::emit_variadic_boxed_call(
                ctx, callee_op, sig, rest,
            ),
        ),
        crate::ssa::Type::Closure(sig) => Some(
            crate::ssa_lower_call_closure_emit::emit_closure_callee_with_this(
                ctx,
                (eid, obj),
                callee_op,
                sig,
                rest,
                crate::ssa_lower_call_closure_emit::ClosureThis::Base(t_op),
            ),
        ),
        crate::ssa::Type::FnSig(sig) => Some(crate::ssa_lower_call_fn_indirect::emit_fnsig_callee(
            ctx,
            (eid, obj),
            callee_op,
            sig,
            rest,
        )),
        // a read the any-method lane's admission should have claimed
        // (see its `inherited_method` and siblings) lands here: some
        // admitted shape is missing there, not here
        _ => None,
    };
    if t_fresh {
        ctx.emit_drop_value(t_op, t_ty);
    }
    out
}

/// An element read (`fs[0].call(r, x)`) holds its cell the way a field
/// does, and the cell can be a promoted fn-expr. An array some store
/// handed a value of another face (`Ast::face_slots`: a Proxy, a class
/// object) is [`face_elem_read`]'s, whose boxed entry calls those; with
/// no promoted fn-expr in the program nothing reads the thisArg.
pub(super) fn promoted_elem_read(ctx: &LowerCtx<'_>, obj: ExprId) -> bool {
    let Expr::Index { obj: base, .. } = ctx.ast.get_expr(obj) else {
        return false;
    };
    !ctx.ast.fnexpr_recv_fns.is_empty()
        && !ctx
            .expr_types
            .get(base)
            .is_some_and(|t| crate::check::face_slots::elem_hit(&ctx.ast.face_slots, t))
}

/// An element read (`hs[i]`, `hs.at(i)!`) of an array some store handed
/// a function of another face (`Ast::face_slots`).
pub(super) fn face_elem_read(ctx: &LowerCtx<'_>, obj: ExprId) -> bool {
    crate::check::face_slots::elem_source(ctx.ast, obj).is_some_and(|base| {
        ctx.expr_types
            .get(&base)
            .is_some_and(|t| crate::check::face_slots::elem_hit(&ctx.ast.face_slots, t))
    })
}
